//! Windows / Xbox camera backend: Media Foundation source reader in synchronous mode.
//!
//! All COM/MF objects live on one MTA thread (the capture thread, or a short-lived thread for
//! enumeration) so the caller's COM apartment is never touched.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, OnceLock};

use windows::core::{Interface, GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::common::{pick_best, Mode, Target, ThreadSession};
use crate::convert;
use crate::{CameraDevice, CameraSession, CaptureConstraints, CaptureError, CaptureFormat, EndedCallback, FrameCallback, I420Frame};

const VIDEO_STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subtype {
    Nv12,
    Yuy2,
    I420,
    Mjpg,
}

impl Subtype {
    fn from_guid(g: &GUID) -> Option<Subtype> {
        if *g == MFVideoFormat_NV12 {
            Some(Subtype::Nv12)
        } else if *g == MFVideoFormat_YUY2 {
            Some(Subtype::Yuy2)
        } else if *g == MFVideoFormat_I420 || *g == MFVideoFormat_IYUV {
            Some(Subtype::I420)
        } else if *g == MFVideoFormat_MJPG {
            Some(Subtype::Mjpg)
        } else {
            None
        }
    }

    fn rank(self) -> u32 {
        match self {
            Subtype::Nv12 => 0,
            Subtype::Yuy2 => 1,
            Subtype::I420 => 2,
            Subtype::Mjpg => 3,
        }
    }

    /// Minimum bytes per row of the (first) plane.
    fn min_stride(self, width: u32) -> usize {
        match self {
            Subtype::Yuy2 => (width as usize).div_ceil(2) * 4,
            _ => width as usize,
        }
    }

    /// Minimum bytes the converter reads for a frame at luma stride `stride` (the last row of
    /// each plane need not be padded to the stride).
    fn frame_len(self, stride: usize, width: u32, height: u32) -> usize {
        let (w, h) = (width as usize, height as usize);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        if h == 0 {
            return 0;
        }
        match self {
            Subtype::Nv12 => stride * (h + ch - 1) + cw * 2,
            Subtype::Yuy2 => stride * (h - 1) + cw * 4,
            Subtype::I420 => {
                let cs = stride.div_ceil(2);
                stride * h + cs * ch + cs * (ch - 1) + cw
            }
            Subtype::Mjpg => 0,
        }
    }
}

fn map_hr(what: &str, e: windows::core::Error) -> CaptureError {
    if e.code() == E_ACCESSDENIED {
        CaptureError::NotAllowed(format!("{what}: camera access denied (check the Windows camera privacy settings)"))
    } else {
        CaptureError::NotReadable(format!("{what}: {e}"))
    }
}

struct ComGuard;

impl ComGuard {
    fn init_mta() -> Result<ComGuard, CaptureError> {
        // SAFETY: called on a thread we own, balanced by CoUninitialize in Drop.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_err() {
            return Err(CaptureError::NotReadable(format!("CoInitializeEx failed: {hr}")));
        }
        Ok(ComGuard)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct MfGuard;

impl MfGuard {
    fn start() -> Result<MfGuard, CaptureError> {
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }.map_err(|e| map_hr("MFStartup", e))?;
        Ok(MfGuard)
    }
}

impl Drop for MfGuard {
    fn drop(&mut self) {
        let _ = unsafe { MFShutdown() };
    }
}

/// Runs `f` on a fresh MTA thread with Media Foundation started.
fn on_mf_thread<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, CaptureError> + Send + 'static,
) -> Result<T, CaptureError> {
    std::thread::Builder::new()
        .name("nsc-capture-mf-enum".into())
        .spawn(move || {
            let _com = ComGuard::init_mta()?;
            let _mf = MfGuard::start()?;
            f()
        })
        .map_err(|e| CaptureError::NotReadable(format!("failed to spawn thread: {e}")))?
        .join()
        .map_err(|_| CaptureError::NotReadable("camera enumeration thread panicked".into()))?
}

fn create_attributes(initial: u32) -> windows::core::Result<IMFAttributes> {
    let mut attrs: Option<IMFAttributes> = None;
    unsafe { MFCreateAttributes(&mut attrs, initial)? };
    attrs.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER))
}

fn get_string(attrs: &IMFAttributes, key: &GUID) -> Option<String> {
    let mut p = PWSTR::null();
    let mut len = 0u32;
    unsafe { attrs.GetAllocatedString(key, &mut p, &mut len) }.ok()?;
    if p.is_null() {
        return None;
    }
    // SAFETY: MF returned `len` UTF-16 units at `p`, which we must free with CoTaskMemFree.
    let s = unsafe {
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len as usize));
        CoTaskMemFree(Some(p.0 as *const _));
        s
    };
    Some(s)
}

struct VidcapDevice {
    label: String,
    symbolic_link: String,
}

/// Must run on a thread with COM and MF initialized.
fn list_devices() -> Result<Vec<VidcapDevice>, CaptureError> {
    let attrs = create_attributes(1).map_err(|e| map_hr("MFCreateAttributes", e))?;
    unsafe { attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID) }
        .map_err(|e| map_hr("SetGUID", e))?;

    let mut array: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut count = 0u32;
    unsafe { MFEnumDeviceSources(&attrs, &mut array, &mut count) }.map_err(|e| map_hr("MFEnumDeviceSources", e))?;
    let mut activates = Vec::with_capacity(count as usize);
    if !array.is_null() {
        // SAFETY: MF returned `count` activation pointers; taking each Option releases it when
        // dropped, and the array itself is CoTaskMemAlloc'ed.
        unsafe {
            for i in 0..count as usize {
                if let Some(a) = (*array.add(i)).take() {
                    activates.push(a);
                }
            }
            CoTaskMemFree(Some(array as *const _));
        }
    }

    let mut out = Vec::with_capacity(activates.len());
    for a in &activates {
        let Some(symbolic_link) = get_string(a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK) else {
            continue;
        };
        let label = get_string(a, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME).unwrap_or_else(|| "Camera".to_string());
        out.push(VidcapDevice { label, symbolic_link });
    }
    Ok(out)
}

/// `\\?\usb#vid_046d&pid_085e&mi_00#7&1a2b&0&0000#{e5323777-...}\global` -> the device-instance part.
fn group_id_from_link(link: &str) -> String {
    let s = link.strip_prefix(r"\\?\").unwrap_or(link);
    let s = s.split("#{").next().unwrap_or(s);
    s.to_ascii_lowercase()
}

pub fn enumerate_cameras() -> Result<Vec<CameraDevice>, CaptureError> {
    let devices = on_mf_thread(list_devices)?;
    Ok(devices
        .into_iter()
        .map(|d| CameraDevice {
            group_id: group_id_from_link(&d.symbolic_link),
            id: d.symbolic_link,
            label: d.label,
            facing_mode: None,
        })
        .collect())
}

fn qpc_now_us() -> i64 {
    static FREQ: OnceLock<i64> = OnceLock::new();
    let freq = *FREQ.get_or_init(|| {
        let mut f = 0i64;
        let _ = unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    let mut c = 0i64;
    let _ = unsafe { QueryPerformanceCounter(&mut c) };
    (c as i128 * 1_000_000 / freq as i128) as i64
}

/// The negotiated output of the source reader.
#[derive(Clone, Copy, Debug)]
struct OutputType {
    subtype: Subtype,
    width: u32,
    height: u32,
    fps: f64,
    /// MF_MT_DEFAULT_STRIDE (or computed); used when the buffer has no 2D interface.
    default_stride: i32,
}

fn frame_size(t: &IMFMediaType) -> Option<(u32, u32)> {
    let v = unsafe { t.GetUINT64(&MF_MT_FRAME_SIZE) }.ok()?;
    let (w, h) = ((v >> 32) as u32, v as u32);
    (w > 0 && h > 0).then_some((w, h))
}

fn frame_rate(t: &IMFMediaType) -> Option<f64> {
    let v = unsafe { t.GetUINT64(&MF_MT_FRAME_RATE) }.ok()?;
    let (num, den) = ((v >> 32) as u32, v as u32);
    (num > 0 && den > 0).then(|| num as f64 / den as f64)
}

fn read_output_type(reader: &IMFSourceReader, fallback_fps: f64) -> Result<OutputType, CaptureError> {
    let t = unsafe { reader.GetCurrentMediaType(VIDEO_STREAM) }.map_err(|e| map_hr("GetCurrentMediaType", e))?;
    let guid = unsafe { t.GetGUID(&MF_MT_SUBTYPE) }.map_err(|e| map_hr("MF_MT_SUBTYPE", e))?;
    let subtype = Subtype::from_guid(&guid)
        .ok_or_else(|| CaptureError::NotReadable(format!("source reader produced unsupported subtype {guid:?}")))?;
    let (width, height) =
        frame_size(&t).ok_or_else(|| CaptureError::NotReadable("media type has no frame size".into()))?;
    let fps = frame_rate(&t).unwrap_or(fallback_fps);
    let default_stride = match unsafe { t.GetUINT32(&MF_MT_DEFAULT_STRIDE) } {
        Ok(s) => s as i32,
        Err(_) => unsafe { MFGetStrideForBitmapInfoHeader(guid.data1, width) }
            .unwrap_or(subtype.min_stride(width) as i32),
    };
    Ok(OutputType { subtype, width, height, fps, default_stride })
}

struct Capture {
    reader: IMFSourceReader,
    out: OutputType,
}

impl Capture {
    /// Must run on the capture thread with COM (MTA) and MF initialized.
    fn open(device_id: Option<&str>, constraints: CaptureConstraints) -> Result<Capture, CaptureError> {
        let devices = list_devices()?;
        let link = match device_id.filter(|s| !s.is_empty()) {
            None => devices.first().map(|d| d.symbolic_link.clone()),
            Some(id) => devices.iter().find(|d| d.symbolic_link.eq_ignore_ascii_case(id)).map(|d| d.symbolic_link.clone()),
        }
        .ok_or(CaptureError::NotFound)?;

        let attrs = create_attributes(2).map_err(|e| map_hr("MFCreateAttributes", e))?;
        let wide: Vec<u16> = link.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            attrs
                .SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)
                .map_err(|e| map_hr("SetGUID", e))?;
            attrs
                .SetString(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, PCWSTR(wide.as_ptr()))
                .map_err(|e| map_hr("SetString", e))?;
        }
        let source = unsafe { MFCreateDeviceSource(&attrs) }.map_err(|e| map_hr("MFCreateDeviceSource", e))?;
        // The reader shuts the source down when it is released.
        let reader = match unsafe { MFCreateSourceReaderFromMediaSource(&source, None) } {
            Ok(r) => r,
            Err(e) => {
                let _ = unsafe { source.Shutdown() };
                return Err(map_hr("MFCreateSourceReaderFromMediaSource", e));
            }
        };
        drop(source);

        unsafe {
            let _ = reader.SetStreamSelection(ALL_STREAMS, false);
            reader.SetStreamSelection(VIDEO_STREAM, true).map_err(|e| map_hr("SetStreamSelection", e))?;
        }

        let target = Target::from_constraints(&constraints);
        let mut types: Vec<IMFMediaType> = Vec::new();
        let mut modes: Vec<Mode> = Vec::new();
        for index in 0u32.. {
            let t = match unsafe { reader.GetNativeMediaType(VIDEO_STREAM, index) } {
                Ok(t) => t,
                Err(e) if e.code() == MF_E_NO_MORE_TYPES => break,
                Err(e) => {
                    if types.is_empty() {
                        return Err(map_hr("GetNativeMediaType", e));
                    }
                    log::debug!("GetNativeMediaType({index}): {e}");
                    break;
                }
            };
            let Some(subtype) = unsafe { t.GetGUID(&MF_MT_SUBTYPE) }.ok().as_ref().and_then(Subtype::from_guid) else {
                continue;
            };
            let Some((width, height)) = frame_size(&t) else { continue };
            let fps = frame_rate(&t).unwrap_or(target.fps);
            modes.push(Mode { width, height, fps, format_rank: subtype.rank() });
            types.push(t);
        }
        let best = pick_best(&modes, &target).ok_or_else(|| {
            CaptureError::NotReadable("camera offers no supported media type (NV12/YUY2/I420/MJPG)".into())
        })?;
        unsafe { reader.SetCurrentMediaType(VIDEO_STREAM, None, &types[best]) }
            .map_err(|e| map_hr("SetCurrentMediaType", e))?;
        let out = read_output_type(&reader, modes[best].fps)?;
        Ok(Capture { reader, out })
    }

    fn format(&self) -> CaptureFormat {
        CaptureFormat { width: self.out.width, height: self.out.height, frame_rate: self.out.fps }
    }

    fn run(mut self, stop: &AtomicBool, mut on_frame: FrameCallback, on_ended: EndedCallback) {
        let mut last_ts = i64::MIN;
        let mut bad_frames: u32 = 0;
        while !stop.load(Ordering::SeqCst) {
            let mut flags = 0u32;
            let mut sample: Option<IMFSample> = None;
            let r = unsafe { self.reader.ReadSample(VIDEO_STREAM, 0, None, Some(&mut flags), None, Some(&mut sample)) };
            if let Err(e) = r {
                let code = e.code();
                if code == MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED || code == MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED {
                    log::info!("camera stream ended (device lost or taken by another app): {e}");
                } else {
                    log::warn!("camera ReadSample failed, stopping capture: {e}");
                }
                break;
            }
            let flags = flags as i32;
            if flags & MF_SOURCE_READERF_ERROR.0 != 0 {
                log::warn!("camera source reader reported a stream error");
                break;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 != 0 {
                log::info!("camera stream ended");
                break;
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 != 0 {
                match read_output_type(&self.reader, self.out.fps) {
                    Ok(t) => self.out = t,
                    Err(e) => {
                        log::warn!("camera media type changed to something unusable: {e}");
                        break;
                    }
                }
            }
            let Some(sample) = sample else { continue };
            let now = qpc_now_us();
            match self.convert(&sample) {
                Some(mut f) => {
                    bad_frames = 0;
                    f.timestamp_us = if now > last_ts { now } else { last_ts + 1 };
                    last_ts = f.timestamp_us;
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    on_frame(f);
                }
                None => {
                    bad_frames += 1;
                    if bad_frames == 30 {
                        log::warn!("camera produced 30 consecutive unusable frames ({:?})", self.out.subtype);
                    }
                }
            }
        }
        // Flush is best effort; releasing the reader shuts the media source down.
        let _ = unsafe { self.reader.Flush(ALL_STREAMS) };
        if !stop.load(Ordering::SeqCst) {
            on_ended();
        }
    }

    fn convert(&self, sample: &IMFSample) -> Option<I420Frame> {
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }.ok()?;
        let out = self.out;
        if out.subtype == Subtype::Mjpg {
            let locked = Locked1D::lock(&buffer)?;
            return match convert::mjpeg_to_i420(locked.data()) {
                Ok(f) => Some(f),
                Err(e) => {
                    log::debug!("dropping corrupt MJPEG frame: {e}");
                    None
                }
            };
        }

        // Prefer the 2D interface: it reports the real pitch of the locked surface.
        if let Ok(b2) = buffer.cast::<IMF2DBuffer2>() {
            if let Some(locked) = Locked2D::lock2(&b2) {
                return convert_raw(out, locked.data(), locked.pitch);
            }
        }
        if let Ok(b1) = buffer.cast::<IMF2DBuffer>() {
            if let Some(locked) = Locked2D::lock1(&b1, out) {
                return convert_raw(out, locked.data(), locked.pitch);
            }
        }
        let locked = Locked1D::lock(&buffer)?;
        let stride = out.default_stride;
        if stride <= 0 {
            // Bottom-up layouts only occur for RGB subtypes, which we never select.
            log::debug!("unexpected bottom-up stride {stride} for {:?}", out.subtype);
            return None;
        }
        convert_raw(out, locked.data(), stride as usize)
    }
}

fn convert_raw(out: OutputType, data: &[u8], stride: usize) -> Option<I420Frame> {
    let (w, h) = (out.width, out.height);
    match out.subtype {
        Subtype::Nv12 => {
            let uv = data.get(stride.checked_mul(h as usize)?..)?;
            convert::nv12_to_i420(data, stride, uv, stride, w, h)
        }
        Subtype::Yuy2 => convert::yuyv_to_i420(data, stride, w, h),
        Subtype::I420 => convert::i420_contiguous_to_packed(data, stride, stride.div_ceil(2), w, h),
        Subtype::Mjpg => None,
    }
}

/// `IMFMediaBuffer::Lock` held until drop.
struct Locked1D<'a> {
    buffer: &'a IMFMediaBuffer,
    ptr: *mut u8,
    len: usize,
}

impl<'a> Locked1D<'a> {
    fn lock(buffer: &'a IMFMediaBuffer) -> Option<Self> {
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        unsafe { buffer.Lock(&mut ptr, None, Some(&mut len)) }.ok()?;
        if ptr.is_null() {
            let _ = unsafe { buffer.Unlock() };
            return None;
        }
        Some(Locked1D { buffer, ptr, len: len as usize })
    }

    fn data(&self) -> &[u8] {
        // SAFETY: valid while locked.
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
}

impl Drop for Locked1D<'_> {
    fn drop(&mut self) {
        let _ = unsafe { self.buffer.Unlock() };
    }
}

/// `IMF2DBuffer::Lock2D` / `IMF2DBuffer2::Lock2DSize` held until drop.
struct Locked2D<'a> {
    buffer: &'a IMF2DBuffer,
    scanline0: *mut u8,
    pitch: usize,
    len: usize,
}

impl<'a> Locked2D<'a> {
    fn lock2(buffer: &'a IMF2DBuffer2) -> Option<Self> {
        let mut scanline0 = std::ptr::null_mut();
        let mut pitch = 0i32;
        let mut start = std::ptr::null_mut();
        let mut total = 0u32;
        unsafe { buffer.Lock2DSize(MF2DBuffer_LockFlags_Read, &mut scanline0, &mut pitch, &mut start, &mut total) }
            .ok()?;
        let base: &IMF2DBuffer = buffer;
        let unlock = || {
            let _ = unsafe { base.Unlock2D() };
        };
        if scanline0.is_null() || pitch <= 0 || (scanline0 as usize) < (start as usize) {
            unlock();
            return None;
        }
        let offset = scanline0 as usize - start as usize;
        let len = (total as usize).saturating_sub(offset);
        Some(Locked2D { buffer: base, scanline0, pitch: pitch as usize, len })
    }

    fn lock1(buffer: &'a IMF2DBuffer, out: OutputType) -> Option<Self> {
        let mut scanline0 = std::ptr::null_mut();
        let mut pitch = 0i32;
        unsafe { buffer.Lock2D(&mut scanline0, &mut pitch) }.ok()?;
        if scanline0.is_null() || pitch <= 0 || (pitch as usize) < out.subtype.min_stride(out.width) {
            let _ = unsafe { buffer.Unlock2D() };
            return None;
        }
        // Lock2D doesn't report a length; the contract is a full image at `pitch`.
        let len = out.subtype.frame_len(pitch as usize, out.width, out.height);
        Some(Locked2D { buffer, scanline0, pitch: pitch as usize, len })
    }

    fn data(&self) -> &[u8] {
        // SAFETY: valid while locked.
        unsafe { std::slice::from_raw_parts(self.scanline0, self.len) }
    }
}

impl Drop for Locked2D<'_> {
    fn drop(&mut self) {
        let _ = unsafe { self.buffer.Unlock2D() };
    }
}

pub fn open_camera(
    device_id: Option<&str>,
    constraints: CaptureConstraints,
    on_frame: FrameCallback,
    on_ended: EndedCallback,
) -> Result<Box<dyn CameraSession>, CaptureError> {
    let device_id = device_id.map(str::to_owned);
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let (tx, rx) = mpsc::channel::<Result<CaptureFormat, CaptureError>>();

    let thread = std::thread::Builder::new()
        .name("nsc-capture-mf".into())
        .spawn(move || {
            let setup = (|| {
                let com = ComGuard::init_mta()?;
                let mf = MfGuard::start()?;
                let capture = Capture::open(device_id.as_deref(), constraints)?;
                Ok::<_, CaptureError>((com, mf, capture))
            })();
            // Drop order matters: capture (COM objects) before MF shutdown before CoUninitialize.
            let (_com, _mf, capture) = match setup {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let format = capture.format();
            if tx.send(Ok(format)).is_err() {
                return;
            }
            log::info!(
                "Media Foundation capture started: {:?} {}x{} @ {:.2} fps",
                capture.out.subtype,
                format.width,
                format.height,
                format.frame_rate
            );
            capture.run(&thread_stop, on_frame, on_ended);
        })
        .map_err(|e| CaptureError::NotReadable(format!("failed to spawn capture thread: {e}")))?;

    match rx.recv() {
        Ok(Ok(format)) => Ok(Box::new(ThreadSession::new(format, stop, thread))),
        Ok(Err(e)) => {
            let _ = thread.join();
            Err(e)
        }
        Err(_) => {
            let _ = thread.join();
            Err(CaptureError::NotReadable("camera capture thread exited during setup".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn group_id_strips_interface_guid() {
        let link = r"\\?\USB#VID_046D&PID_085E&MI_00#7&1a2b3c&0&0000#{e5323777-f976-4f5b-9b55-b94699c46e44}\GLOBAL";
        assert_eq!(group_id_from_link(link), "usb#vid_046d&pid_085e&mi_00#7&1a2b3c&0&0000");
    }
}
