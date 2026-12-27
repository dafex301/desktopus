//! The two things asked of the network: what the newest release is, and one of its files.
use desktopus_core::Result;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;
use ureq::{Agent, Body, http::Response};

const MOST_ANSWER: u64 = 2 << 20;
const MOST_FILE: u64 = 200 << 20;

/// `latest.json`, which `tools/version.mjs --latest` writes for every release. What else is in there is not trusted or used.
#[derive(Deserialize)]
pub struct Latest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub files: BTreeMap<String, Listed>,
}
#[derive(Deserialize)]
pub struct Listed { pub size: u64, pub sha256: String }

/// None when there is no release yet, or its files are from before there were updates.
pub fn latest(url: &str, local: bool) -> Result<Option<Latest>> {
    let Some(mut answer) = get(url, local, 30)? else { return Ok(None) };
    let text = answer.body_mut().with_config().limit(MOST_ANSWER).read_to_vec().map_err(words)?;
    serde_json::from_slice(&text).map(Some).map_err(|_| "GitHub's answer about new versions could not be read.".into())
}

/// Returns the checksum of what arrived.
pub fn download(url: &str, size: u64, to: &Path, local: bool, progress: impl Fn(f32)) -> Result<String> {
    if size == 0 || size > MOST_FILE { return Err("The download has an unlikely size, so it was not started.".into()); }
    let answer = get(url, local, 30 * 60)?.ok_or("The download is not there any more.")?;
    let disk = |e: std::io::Error| format!("The download could not be saved: {e}");
    let (mut body, mut file, mut sum) = (answer.into_body().into_reader(), File::create(to).map_err(disk)?, Sha256::new());
    let (mut buffer, mut got) = (vec![0; 64 << 10], 0);
    loop {
        let n = body.read(&mut buffer).map_err(|_| "The download was cut off. Try again.")?;
        got += n as u64;
        if got > size { return Err("The download is larger than it should be, so it was thrown away.".into()); }
        if n == 0 { break; }
        file.write_all(&buffer[..n]).map_err(disk)?;
        sum.update(&buffer[..n]);
        progress(got as f32 / size as f32);
    }
    if got < size { return Err("The download was cut off. Try again.".into()); }
    file.sync_all().map_err(disk)?;
    Ok(hex(sum))
}

pub fn sha256(file: &Path) -> std::io::Result<String> {
    let (mut file, mut sum) = (File::open(file)?, Sha256::new());
    std::io::copy(&mut file, &mut sum)?;
    Ok(hex(sum))
}

fn hex(sum: Sha256) -> String { sum.finalize().iter().map(|b| format!("{b:02x}")).collect() }

/// None when nothing is there. The name of the program is all it tells about itself.
fn get(url: &str, local: bool, seconds: u64) -> Result<Option<Response<Body>>> {
    let time = |s| Some(Duration::from_secs(s));
    // Checked again for every address it is sent on to.
    let mut agent = Agent::config_builder().https_only(!local).max_redirects(5).http_status_as_error(false).user_agent("Desktopus").tls_config(tls())
        .timeout_global(time(seconds)).timeout_connect(time(15)).timeout_recv_response(time(20)).timeout_per_read(time(30));
    if local { agent = agent.proxy(None); }
    let answer = agent.build().new_agent().get(url).call().map_err(words)?;
    match answer.status().as_u16() {
        200 => Ok(Some(answer)),
        404 => Ok(None),
        403 | 429 => Err("GitHub was asked too often from this internet connection. Try again in an hour.".into()),
        code => Err(format!("GitHub does not answer as expected ({code}). Try again later.")),
    }
}

#[cfg(not(target_os = "linux"))]
fn tls() -> ureq::tls::TlsConfig {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build()
}
#[cfg(target_os = "linux")]
fn tls() -> ureq::tls::TlsConfig {
    // Set for the whole program. Whoever was first is fine.
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::tls::TlsConfig::default()
}

fn words(e: ureq::Error) -> String {
    use ureq::Error::*;
    match e {
        Io(_) | Timeout(_) | HostNotFound | ConnectionFailed => "GitHub cannot be reached. Check the internet connection.".into(),
        e => format!("GitHub cannot be reached: {e}"),
    }
}
