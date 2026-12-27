//! Linux: every connected output in /sys/class/drm leads to an i2c channel.
//! Needs the i2c-dev module and packaging/71-desktopus-monitors.rules.
use super::protocol;
use super::{Fault, Feature, Info, Screen, Screens};
use crate::Result;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

const MONITOR_ADDRESS: libc::c_ulong = 0x37;
const I2C_SLAVE: libc::c_ulong = 0x0703;

pub struct SystemScreens;

struct Panel {
    info: Info,
    /// `/dev/i2c-4`, or None when the graphics driver shows no channel.
    channel: Option<PathBuf>,
}

impl Screens for SystemScreens {
    fn list(&self) -> Result<Vec<Box<dyn Screen>>> {
        Ok(find(Path::new("/sys/class/drm")).into_iter().map(|p| Box::new(p) as Box<dyn Screen>).collect())
    }
}

fn find(root: &Path) -> Vec<Panel> {
    let mut outputs: Vec<PathBuf> = fs::read_dir(root).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    outputs.sort();
    outputs
        .iter()
        .filter_map(|output| {
            let edid = fs::read(output.join("edid")).ok()?;
            let id = protocol::edid_id(&edid)?;
            // "card1-DP-2"
            let port = output.file_name()?.to_string_lossy().into_owned();
            let kind = port.split_once('-')?.1;
            // Laptop panels do not speak DDC/CI.
            if ["eDP", "LVDS", "DSI"].iter().any(|k| kind.starts_with(k)) {
                return None;
            }
            Some(Panel {
                info: Info {
                    key: format!("{id}-{port}"),
                    name: protocol::edid_name(&edid)?,
                    maker: protocol::brand(&id).into(),
                    connection: if kind.starts_with("DP") { "DisplayPort" } else { kind.split('-').next()? }.into(),
                    hdr: false,
            hdr_ready: false,
                    built_in: false,
                    in_use: true,
                    area: None,
                },
                channel: channel(output),
            })
        })
        .collect()
}

/// DisplayPort outputs hold their own i2c folder. The others link to one as "ddc".
fn channel(output: &Path) -> Option<PathBuf> {
    let bus = |dir: &Path| {
        let mut names = fs::read_dir(dir).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned());
        names.find(|n| n.strip_prefix("i2c-").is_some_and(|n| n.parse::<u32>().is_ok()))
    };
    let linked = || Some(fs::canonicalize(output.join("ddc")).ok()?.file_name()?.to_string_lossy().into_owned());
    let name = bus(output).or_else(|| linked().filter(|n| n.starts_with("i2c-")))?;
    Some(Path::new("/dev").join(name))
}

fn failed(e: impl std::fmt::Display) -> Fault {
    Fault::Failed(e.to_string())
}

impl Panel {
    fn open(&self) -> std::result::Result<File, Fault> {
        let path = self.channel.as_ref().ok_or_else(|| failed("The graphics driver offers no channel to this monitor"))?;
        let file = OpenOptions::new().read(true).write(true).open(path).map_err(|e| failed(format!("{}: {e}", path.display())))?;
        if unsafe { libc::ioctl(file.as_raw_fd(), I2C_SLAVE as _, MONITOR_ADDRESS) } < 0 {
            return Err(failed(std::io::Error::last_os_error()));
        }
        Ok(file)
    }

    fn ask(&self, data: &[u8], wait: u64) -> std::result::Result<Vec<u8>, Fault> {
        let mut file = self.open()?;
        file.write_all(&protocol::request(data)).map_err(failed)?;
        sleep(Duration::from_millis(wait));
        let mut bytes = [0u8; 40];
        let n = file.read(&mut bytes).map_err(failed)?;
        protocol::reply(&bytes[..n]).map(<[u8]>::to_vec).map_err(Fault::Failed)
    }
}

impl Screen for Panel {
    fn info(&self) -> Info {
        self.info.clone()
    }

    fn capabilities(&mut self) -> std::result::Result<String, Fault> {
        let mut text = vec![];
        // The text comes in pieces of up to 32 bytes. An empty piece ends it.
        while text.len() < 4096 {
            let [high, low] = (text.len() as u16).to_be_bytes();
            let mut tries = 0;
            let piece = loop {
                match self.ask(&[0xf3, high, low], 60) {
                    Ok(p) if p.len() >= 3 && p[..3] == [0xe3, high, low] => break p[3..].to_vec(),
                    Err(e) if tries == 4 => return Err(e),
                    Ok(_) if tries == 4 => return Err(failed("The list of settings was damaged")),
                    _ => tries += 1,
                }
                sleep(Duration::from_millis(60));
            };
            if piece.is_empty() {
                break;
            }
            text.extend(piece);
            sleep(Duration::from_millis(50));
        }
        Ok(String::from_utf8_lossy(&text).trim_end_matches('\0').to_string())
    }

    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        let data = self.ask(&[0x01, feature.code()], 50)?;
        protocol::value(&data, feature.code()).map_err(Fault::Failed)?.ok_or(Fault::Unsupported)
    }

    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        let [high, low] = value.to_be_bytes();
        self.open()?.write_all(&protocol::request(&[0x03, feature.code(), high, low])).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_channel_of_each_output() {
        let root = std::env::temp_dir().join(format!("desktopus-drm-{}", std::process::id()));
        let mut edid = vec![0u8; 128];
        edid[..12].copy_from_slice(&[0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0x05, 0xe3, 0x42, 0xb4]);
        for output in ["card1-DP-1", "card1-HDMI-A-1", "card1-eDP-1", "card1-DP-2"] {
            fs::create_dir_all(root.join(output)).unwrap();
            // An unused output has an empty EDID.
            fs::write(root.join(output).join("edid"), if output == "card1-DP-2" { &[] } else { &edid[..] }).unwrap();
        }
        fs::create_dir_all(root.join("card1-DP-1/i2c-7")).unwrap();
        fs::create_dir_all(root.join("devices/i2c-3")).unwrap();
        std::os::unix::fs::symlink(root.join("devices/i2c-3"), root.join("card1-HDMI-A-1/ddc")).unwrap();
        let found: Vec<_> = find(&root).into_iter().map(|p| (p.info.key, p.info.connection, p.channel.unwrap())).collect();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, [
            ("AOCB442-card1-DP-1".into(), "DisplayPort".into(), PathBuf::from("/dev/i2c-7")),
            ("AOCB442-card1-HDMI-A-1".into(), "HDMI".into(), PathBuf::from("/dev/i2c-3")),
        ]);
    }
}
