//! The live picture of a camera, through Media Foundation. It only opens the video stream, in a format the camera
//! offers itself, and sends the camera nothing else.
use crate::live::Pictures;
use crate::looks::Picture;
use kit::Result;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::core::{GUID, HRESULT, PWSTR, Ref, implement};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
/// At most about 30 pictures a second.
const LEAST: Duration = Duration::from_millis(28);

fn text(e: windows::core::Error) -> String {
    match e.code() {
        E_ACCESSDENIED => "Access to the camera was refused. Check your system's privacy settings.".into(),
        MF_E_HW_MFT_FAILED_START_STREAMING | MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED => "The camera is busy. Close it in other programs, such as OBS, and try again.".into(),
        _ => format!("Windows reported: {}", e.message()),
    }
}

struct Media(bool);
impl Media {
    fn start() -> windows::core::Result<Self> {
        unsafe {
            let com = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
            MFStartup(MF_VERSION, MFSTARTUP_LITE).inspect_err(|_| if com { CoUninitialize() })?;
            Ok(Self(com))
        }
    }
}
impl Drop for Media { fn drop(&mut self) { unsafe { let _ = MFShutdown(); if self.0 { CoUninitialize(); } } } }

struct Arrived { result: HRESULT, flags: u32, sample: Option<IMFSample> }
// Media Foundation's samples may be used on any thread.
unsafe impl Send for Arrived {}
/// Media Foundation calls this from its own thread. Waiting for it can end at any time, unlike waiting inside `ReadSample`.
#[implement(IMFSourceReaderCallback)]
struct Inbox(Sender<Arrived>);
#[allow(non_snake_case)]
impl IMFSourceReaderCallback_Impl for Inbox_Impl {
    fn OnReadSample(&self, result: HRESULT, _: u32, flags: u32, _: i64, sample: Ref<IMFSample>) -> windows::core::Result<()> {
        let _ = self.0.send(Arrived { result, flags, sample: sample.cloned() });
        Ok(())
    }
    fn OnFlush(&self, _: u32) -> windows::core::Result<()> { Ok(()) }
    fn OnEvent(&self, _: u32, _: Ref<IMFMediaEvent>) -> windows::core::Result<()> { Ok(()) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Format { w: u32, h: u32, rate: f32, /** Media Foundation can turn it into pixels without a rare decoder. */ usual: bool }
/// The best first: close to 1280 x 720 but not larger, and close to 30 pictures a second but not more.
fn order(f: &Format) -> (bool, bool, bool, i32, i64) {
    let size = i64::from(f.w) * i64::from(f.h);
    (!f.usual, f.w > 1280 || f.h > 720, f.rate > 30.5, -(f.rate.min(30.0).round() as i32), (size - 1280 * 720).abs())
}

// The order of the fields is the order in which they go.
pub struct Camera { reader: IMFSourceReader, source: IMFMediaSource, get: Receiver<Arrived>, size: (usize, usize), stride: isize, last: Option<Instant>, _media: Media }
impl Drop for Camera { fn drop(&mut self) { unsafe { let _ = self.source.Shutdown(); } } }

fn string(a: &IMFActivate, key: &GUID) -> String {
    let (mut p, mut len) = (PWSTR::null(), 0);
    unsafe {
        if a.GetAllocatedString(key, &mut p, &mut len).is_err() { return String::new(); }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
/// DirectShow and Media Foundation give the same path with another class at its end.
fn place(path: &str) -> String { path.rsplit_once('#').map_or(path, |p| p.0).to_lowercase() }

fn find(path: &str) -> windows::core::Result<Option<IMFActivate>> {
    unsafe {
        let mut want = None;
        MFCreateAttributes(&mut want, 1)?;
        let want = want.unwrap();
        want.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        MFEnumDeviceSources(&want, &mut list, &mut count)?;
        let all: Vec<IMFActivate> = (0..count as usize).filter_map(|i| list.add(i).read()).collect();
        CoTaskMemFree(Some(list as _));
        Ok(all.into_iter().find(|a| place(&string(a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK)) == place(path)))
    }
}

impl Camera {
    /// `path` is what the system calls the camera.
    pub fn open(path: &str) -> Result<Self> {
        let media = Media::start().map_err(text)?;
        let found = find(path).map_err(text)?.ok_or("No camera was found")?;
        Self::start(media, &found).map_err(text)
    }
    fn start(media: Media, found: &IMFActivate) -> windows::core::Result<Self> {
        unsafe {
            let source: IMFMediaSource = found.ActivateObject()?;
            let (send, get) = channel();
            let reader = (|| {
                let mut how = None;
                MFCreateAttributes(&mut how, 2)?;
                let how = how.unwrap();
                // Lets the reader turn what the camera sends into plain pixels.
                how.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)?;
                how.SetUnknown(&MF_SOURCE_READER_ASYNC_CALLBACK, &IMFSourceReaderCallback::from(Inbox(send)))?;
                MFCreateSourceReaderFromMediaSource(&source, &how)
            })();
            let reader = match reader { Ok(r) => r, Err(e) => { let _ = source.Shutdown(); return Err(e); } };
            let mut me = Self { reader, source, get, size: (0, 0), stride: 0, last: None, _media: media };
            me.choose()?;
            me.ask()?;
            Ok(me)
        }
    }
    fn ask(&self) -> windows::core::Result<()> { unsafe { self.reader.ReadSample(VIDEO, 0, None, None, None, None) } }
    fn choose(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            self.reader.SetStreamSelection(VIDEO, true)?;
            let mut all = vec![];
            while let Ok(t) = self.reader.GetNativeMediaType(VIDEO, all.len() as u32) {
                let two = |key| { let v = t.GetUINT64(key).unwrap_or(0); ((v >> 32) as u32, v as u32) };
                let ((w, h), (a, b)) = (two(&MF_MT_FRAME_SIZE), two(&MF_MT_FRAME_RATE));
                let usual = t.GetGUID(&MF_MT_SUBTYPE).is_ok_and(|s| [MFVideoFormat_MJPG, MFVideoFormat_NV12, MFVideoFormat_YUY2].contains(&s));
                all.push((Format { w, h, rate: a as f32 / b.max(1) as f32, usual }, t));
            }
            all.sort_by_key(|f| order(&f.0));
            let pixels = MFCreateMediaType()?;
            pixels.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            pixels.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            let mut last = Err(MF_E_INVALIDMEDIATYPE.into());
            for (_, native) in &all {
                last = self.reader.SetCurrentMediaType(VIDEO, None, native).and_then(|_| self.reader.SetCurrentMediaType(VIDEO, None, &pixels));
                if last.is_ok() { break; }
            }
            last?;
            self.measure()
        }
    }
    fn measure(&mut self) -> windows::core::Result<()> {
        unsafe {
            let now = self.reader.GetCurrentMediaType(VIDEO)?;
            let size = now.GetUINT64(&MF_MT_FRAME_SIZE)?;
            self.size = ((size >> 32) as usize, size as u32 as usize);
            // Below zero: the last row comes first.
            self.stride = now.GetUINT32(&MF_MT_DEFAULT_STRIDE).map_or(self.size.0 as isize * 4, |s| s as i32 as isize);
            Ok(())
        }
    }
    fn picture(&self, sample: &IMFSample) -> windows::core::Result<Option<Picture>> {
        unsafe {
            let buffer = sample.ConvertToContiguousBuffer()?;
            let (mut p, mut len) = (std::ptr::null_mut(), 0);
            buffer.Lock(&mut p, None, Some(&mut len))?;
            let ((w, h), pitch) = (self.size, self.stride.unsigned_abs());
            let fits = w > 0 && h > 0 && pitch >= w * 4 && pitch.is_multiple_of(4) && len as usize >= pitch * h && (p as usize).is_multiple_of(4);
            let picture = fits.then(|| {
                let all = std::slice::from_raw_parts(p.cast::<u32>(), pitch / 4 * h);
                Picture::shrink(w, h, |y| { let y = if self.stride < 0 { h - 1 - y } else { y }; &all[y * pitch / 4..][..w] })
            });
            buffer.Unlock()?;
            Ok(picture)
        }
    }
}

impl Pictures for Camera {
    fn next(&mut self) -> Result<Option<Picture>> {
        let got = match self.get.recv_timeout(Duration::from_millis(50)) { Ok(g) => g, Err(RecvTimeoutError::Timeout) => return Ok(None), Err(_) => return Err("The camera is no longer connected".into()) };
        got.result.ok().map_err(text)?;
        let flag = |f: MF_SOURCE_READER_FLAG| got.flags & f.0 as u32 != 0;
        if flag(MF_SOURCE_READERF_ERROR) || flag(MF_SOURCE_READERF_ENDOFSTREAM) { return Err("The camera is no longer connected".into()); }
        if flag(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) { self.measure().map_err(text)?; }
        let mut picture = None;
        if let Some(s) = &got.sample && self.last.is_none_or(|l| l.elapsed() >= LEAST) {
            self.last = Some(Instant::now());
            picture = self.picture(s).map_err(text)?;
        }
        self.ask().map_err(text)?;
        Ok(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_modest_format_is_chosen() {
        let f = |w, h, rate, usual| Format { w, h, rate, usual };
        let mut all = [f(3840, 2160, 30.0, true), f(1280, 720, 60.0, true), f(1280, 720, 10.0, true), f(640, 480, 30.0, true), f(1280, 720, 30.0, false), f(1280, 720, 29.97, true), f(1920, 1080, 30.0, true)];
        all.sort_by_key(order);
        assert_eq!(all[..2], [f(1280, 720, 29.97, true), f(640, 480, 30.0, true)]);
        // A camera that only has large pictures gives its smallest.
        assert_eq!([f(3840, 2160, 30.0, true), f(1920, 1080, 30.0, true)].iter().min_by_key(|f| order(f)), Some(&f(1920, 1080, 30.0, true)));
    }
    #[test]
    fn the_same_camera_has_the_same_place() {
        assert_eq!(place(r"\\?\USB#VID_3564&PID_FEFB&MI_00#6&1&0&0000#{65e8773d-8f56-11d0-a3b9-00a0c9223196}\global"), place(r"\\?\usb#vid_3564&pid_fefb&mi_00#6&1&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\global"));
    }
}
