//! The live picture of a camera on macOS, through AVFoundation, and asking for the camera and the microphone. It only opens
//! the video stream and changes nothing in the camera.
use crate::live::Pictures;
use crate::looks::Picture;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use kit::Result;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::*;
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::*;
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, channel, sync_channel};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// At most about 30 pictures a second.
const LEAST: Duration = Duration::from_millis(28);
/// The user reads macOS' question and answers it.
const ANSWER: Duration = Duration::from_secs(120);

/// Asks for the camera or the microphone, once: macOS remembers the answer. Waits for it, so never call it on the window's thread.
pub fn allow(camera: bool) -> Result<()> {
    let what = if camera { "camera" } else { "microphone" };
    let kind = unsafe { if camera { AVMediaTypeVideo } else { AVMediaTypeAudio } }.ok_or("This Mac has no such device")?;
    let refused = || Err(format!("macOS does not let Desktopus use the {what}. Allow it in System Settings, Privacy & Security, {}.", if camera { "Camera" } else { "Microphone" }));
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(kind) } {
        AVAuthorizationStatus::Authorized => Ok(()),
        AVAuthorizationStatus::NotDetermined => {
            let (send, get) = channel();
            let done = RcBlock::new(move |yes: Bool| { let _ = send.send(yes.as_bool()); });
            unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(kind, &done) };
            if get.recv_timeout(ANSWER) == Ok(true) { Ok(()) } else { refused() }
        }
        _ => refused(),
    }
}

struct Inbox { send: SyncSender<Picture>, last: Mutex<Option<Instant>> }
define_class!(
    // SAFETY: NSObject has no rules for its children, and this one has no Drop.
    #[unsafe(super(NSObject))]
    #[name = "DesktopusPictures"]
    #[ivars = Inbox]
    struct Taker;
    unsafe impl NSObjectProtocol for Taker {}
    unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for Taker {
        /// macOS calls this on the queue below, one picture after the other.
        #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
        fn took(&self, _: &AVCaptureOutput, sample: &CMSampleBuffer, _: &AVCaptureConnection) {
            let inbox = self.ivars();
            {
                let mut last = crate::live::lock(&inbox.last);
                if last.is_some_and(|l| l.elapsed() < LEAST) { return; }
                *last = Some(Instant::now());
            }
            // Nobody waits for a picture that is late.
            if let Some(p) = picture(sample) { let _ = inbox.send.try_send(p); }
        }
    }
);
impl Taker {
    fn new(send: SyncSender<Picture>) -> Retained<Self> {
        let me = Self::alloc().set_ivars(Inbox { send, last: Mutex::default() });
        unsafe { msg_send![super(me), init] }
    }
}
fn picture(sample: &CMSampleBuffer) -> Option<Picture> {
    let image = unsafe { sample.image_buffer() }?;
    if CVPixelBufferGetPixelFormatType(&image) != kCVPixelFormatType_32BGRA { return None; }
    if unsafe { CVPixelBufferLockBaseAddress(&image, CVPixelBufferLockFlags::ReadOnly) } != kCVReturnSuccess { return None; }
    let (w, h, pitch, p) = (CVPixelBufferGetWidth(&image), CVPixelBufferGetHeight(&image), CVPixelBufferGetBytesPerRow(&image), CVPixelBufferGetBaseAddress(&image));
    let fits = w > 0 && h > 0 && pitch >= w * 4 && pitch.is_multiple_of(4) && !p.is_null() && (p as usize).is_multiple_of(4);
    let picture = fits.then(|| {
        // SAFETY: macOS keeps these rows in place while they are locked.
        let all = unsafe { std::slice::from_raw_parts(p.cast::<u32>(), pitch / 4 * h) };
        Picture::shrink(w, h, |y| &all[y * pitch / 4..][..w])
    });
    unsafe { CVPixelBufferUnlockBaseAddress(&image, CVPixelBufferLockFlags::ReadOnly) };
    picture
}

pub struct Camera { session: Retained<AVCaptureSession>, device: Retained<AVCaptureDevice>, output: Retained<AVCaptureVideoDataOutput>, get: Receiver<Picture>, _taker: Retained<Taker> }
impl Drop for Camera { fn drop(&mut self) { unsafe { self.session.stopRunning(); self.output.setSampleBufferDelegate_queue(None, None); } } }
impl Camera {
    /// `path` is what macOS calls the camera.
    pub fn open(path: &str) -> Result<Self> {
        allow(true)?;
        unsafe {
            let device = AVCaptureDevice::deviceWithUniqueID(&NSString::from_str(path)).ok_or("The device is no longer connected")?;
            let input = AVCaptureDeviceInput::deviceInputWithDevice_error(&device).map_err(|e| format!("macOS reported: {}", e.localizedDescription()))?;
            let session = AVCaptureSession::new();
            let output = AVCaptureVideoDataOutput::new();
            let (send, get) = sync_channel(1);
            let taker = Taker::new(send);
            session.beginConfiguration();
            let fine = session.canAddInput(&input) && session.canAddOutput(&output);
            if fine {
                session.addInput(&input);
                session.addOutput(&output);
                if session.canSetSessionPreset(AVCaptureSessionPreset1280x720) { session.setSessionPreset(AVCaptureSessionPreset1280x720); }
                // The text of kCVPixelBufferPixelFormatTypeKey.
                let kind = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
                let how = NSDictionary::<NSString, AnyObject>::from_slices(&[&*NSString::from_str("PixelFormatType")], &[&*kind as &AnyObject]);
                output.setVideoSettings(Some(&how));
                output.setAlwaysDiscardsLateVideoFrames(true);
                output.setSampleBufferDelegate_queue(Some(ProtocolObject::from_ref(&*taker)), Some(&DispatchQueue::new("dev.desktopus.camera", None)));
            }
            session.commitConfiguration();
            if !fine { return Err("macOS cannot show this camera".into()); }
            session.startRunning();
            Ok(Self { session, device, output, get, _taker: taker })
        }
    }
}
impl Pictures for Camera {
    fn next(&mut self) -> Result<Option<Picture>> {
        match self.get.recv_timeout(Duration::from_millis(50)) {
            Ok(p) => Ok(Some(p)),
            Err(RecvTimeoutError::Timeout) if unsafe { self.device.isConnected() } => Ok(None),
            Err(_) => Err("The camera is no longer connected".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Turns the camera of this Mac on for a moment, and keeps nothing: `cargo test -p pages-media --lib camera -- --ignored --nocapture`.
    /// macOS asks for permission the first time.
    #[test]
    #[ignore]
    fn the_camera_of_this_mac_gives_pictures() {
        let own = desktopus_core::studio::devices().unwrap().into_iter().find(|d| d.kind == desktopus_core::studio::Kind::Camera && d.built_in).unwrap();
        let mut camera = Camera::open(&own.path).unwrap();
        let start = Instant::now();
        let mut n = 0;
        while start.elapsed() < Duration::from_secs(4) { if camera.next().unwrap().is_some() { n += 1; if n == 1 { println!("first picture after {} ms", start.elapsed().as_millis()); } } }
        println!("{n} pictures");
        assert!(n > 20);
    }
}
