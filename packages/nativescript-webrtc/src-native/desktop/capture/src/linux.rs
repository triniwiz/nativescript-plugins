//! Linux camera backend: V4L2 single-planar capture through raw ioctls and mmap streaming I/O.

use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::common::{pick_best, Mode, Target, ThreadSession};
use crate::convert;
use crate::{CameraDevice, CameraSession, CaptureConstraints, CaptureError, CaptureFormat, EndedCallback, FrameCallback, I420Frame};

/// Hand-written subset of `<linux/videodev2.h>`. Layouts match the kernel UAPI on 64-bit
/// targets (checked by the const assertions below); 32-bit targets are not supported.
#[allow(non_camel_case_types, dead_code)]
mod sys {
    use std::mem::{offset_of, size_of};
    use std::os::raw::{c_ulong, c_void};

    pub const fn fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
        (a as u32) | ((b as u32) << 8) | ((c as u32) << 16) | ((d as u32) << 24)
    }

    pub const V4L2_PIX_FMT_YUYV: u32 = fourcc(b'Y', b'U', b'Y', b'V');
    pub const V4L2_PIX_FMT_NV12: u32 = fourcc(b'N', b'V', b'1', b'2');
    pub const V4L2_PIX_FMT_YUV420: u32 = fourcc(b'Y', b'U', b'1', b'2');
    pub const V4L2_PIX_FMT_MJPEG: u32 = fourcc(b'M', b'J', b'P', b'G');
    pub const V4L2_PIX_FMT_JPEG: u32 = fourcc(b'J', b'P', b'E', b'G');

    pub const V4L2_CAP_VIDEO_CAPTURE: u32 = 0x0000_0001;
    pub const V4L2_CAP_STREAMING: u32 = 0x0400_0000;
    pub const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;
    pub const V4L2_CAP_TIMEPERFRAME: u32 = 0x1000;

    pub const V4L2_BUF_TYPE_VIDEO_CAPTURE: u32 = 1;
    pub const V4L2_MEMORY_MMAP: u32 = 1;
    pub const V4L2_FIELD_ANY: u32 = 0;

    pub const V4L2_FRMSIZE_TYPE_DISCRETE: u32 = 1;
    pub const V4L2_FRMIVAL_TYPE_DISCRETE: u32 = 1;

    pub const V4L2_BUF_FLAG_ERROR: u32 = 0x0000_0040;
    pub const V4L2_BUF_FLAG_TIMESTAMP_MASK: u32 = 0x0000_e000;
    pub const V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC: u32 = 0x0000_2000;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_capability {
        pub driver: [u8; 16],
        pub card: [u8; 32],
        pub bus_info: [u8; 32],
        pub version: u32,
        pub capabilities: u32,
        pub device_caps: u32,
        pub reserved: [u32; 3],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_fmtdesc {
        pub index: u32,
        pub type_: u32,
        pub flags: u32,
        pub description: [u8; 32],
        pub pixelformat: u32,
        pub mbus_code: u32,
        pub reserved: [u32; 3],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_frmsize_discrete {
        pub width: u32,
        pub height: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_frmsize_stepwise {
        pub min_width: u32,
        pub max_width: u32,
        pub step_width: u32,
        pub min_height: u32,
        pub max_height: u32,
        pub step_height: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union v4l2_frmsize_union {
        pub discrete: v4l2_frmsize_discrete,
        pub stepwise: v4l2_frmsize_stepwise,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_frmsizeenum {
        pub index: u32,
        pub pixel_format: u32,
        pub type_: u32,
        pub u: v4l2_frmsize_union,
        pub reserved: [u32; 2],
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct v4l2_fract {
        pub numerator: u32,
        pub denominator: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_frmival_stepwise {
        pub min: v4l2_fract,
        pub max: v4l2_fract,
        pub step: v4l2_fract,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union v4l2_frmival_union {
        pub discrete: v4l2_fract,
        pub stepwise: v4l2_frmival_stepwise,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_frmivalenum {
        pub index: u32,
        pub pixel_format: u32,
        pub width: u32,
        pub height: u32,
        pub type_: u32,
        pub u: v4l2_frmival_union,
        pub reserved: [u32; 2],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_pix_format {
        pub width: u32,
        pub height: u32,
        pub pixelformat: u32,
        pub field: u32,
        pub bytesperline: u32,
        pub sizeimage: u32,
        pub colorspace: u32,
        pub priv_: u32,
        pub flags: u32,
        pub ycbcr_enc: u32,
        pub quantization: u32,
        pub xfer_func: u32,
    }

    /// The kernel union includes `struct v4l2_window`, which holds pointers, so the union is
    /// pointer-aligned (8 bytes on 64-bit: `type` is followed by 4 bytes of padding).
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union v4l2_format_union {
        pub pix: v4l2_pix_format,
        pub raw_data: [u8; 200],
        pub _align: [*mut c_void; 1],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_format {
        pub type_: u32,
        pub fmt: v4l2_format_union,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_captureparm {
        pub capability: u32,
        pub capturemode: u32,
        pub timeperframe: v4l2_fract,
        pub extendedmode: u32,
        pub readbuffers: u32,
        pub reserved: [u32; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union v4l2_streamparm_union {
        pub capture: v4l2_captureparm,
        pub raw_data: [u8; 200],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_streamparm {
        pub type_: u32,
        pub parm: v4l2_streamparm_union,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_requestbuffers {
        pub count: u32,
        pub type_: u32,
        pub memory: u32,
        pub capabilities: u32,
        pub flags: u8,
        pub reserved: [u8; 3],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_timecode {
        pub type_: u32,
        pub flags: u32,
        pub frames: u8,
        pub seconds: u8,
        pub minutes: u8,
        pub hours: u8,
        pub userbits: [u8; 4],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub union v4l2_buffer_m {
        pub offset: u32,
        pub userptr: c_ulong,
        pub planes: *mut c_void,
        pub fd: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct v4l2_buffer {
        pub index: u32,
        pub type_: u32,
        pub bytesused: u32,
        pub flags: u32,
        pub field: u32,
        pub timestamp: libc::timeval,
        pub timecode: v4l2_timecode,
        pub sequence: u32,
        pub memory: u32,
        pub m: v4l2_buffer_m,
        pub length: u32,
        pub reserved2: u32,
        /// Anonymous union { __s32 request_fd; __u32 reserved; }.
        pub request_fd: i32,
    }

    // asm-generic ioctl encoding (x86, x86_64, arm, aarch64, riscv; not mips/powerpc/sparc).
    const IOC_WRITE: u32 = 1;
    const IOC_READ: u32 = 2;
    const fn ioc(dir: u32, nr: u32, size: usize) -> u32 {
        (dir << 30) | ((size as u32) << 16) | ((b'V' as u32) << 8) | nr
    }
    const fn ior<T>(nr: u32) -> u32 {
        ioc(IOC_READ, nr, size_of::<T>())
    }
    const fn iow<T>(nr: u32) -> u32 {
        ioc(IOC_WRITE, nr, size_of::<T>())
    }
    const fn iowr<T>(nr: u32) -> u32 {
        ioc(IOC_READ | IOC_WRITE, nr, size_of::<T>())
    }

    pub const VIDIOC_QUERYCAP: u32 = ior::<v4l2_capability>(0);
    pub const VIDIOC_ENUM_FMT: u32 = iowr::<v4l2_fmtdesc>(2);
    pub const VIDIOC_G_FMT: u32 = iowr::<v4l2_format>(4);
    pub const VIDIOC_S_FMT: u32 = iowr::<v4l2_format>(5);
    pub const VIDIOC_REQBUFS: u32 = iowr::<v4l2_requestbuffers>(8);
    pub const VIDIOC_QUERYBUF: u32 = iowr::<v4l2_buffer>(9);
    pub const VIDIOC_QBUF: u32 = iowr::<v4l2_buffer>(15);
    pub const VIDIOC_DQBUF: u32 = iowr::<v4l2_buffer>(17);
    pub const VIDIOC_STREAMON: u32 = iow::<i32>(18);
    pub const VIDIOC_STREAMOFF: u32 = iow::<i32>(19);
    pub const VIDIOC_G_PARM: u32 = iowr::<v4l2_streamparm>(21);
    pub const VIDIOC_S_PARM: u32 = iowr::<v4l2_streamparm>(22);
    pub const VIDIOC_ENUM_FRAMESIZES: u32 = iowr::<v4l2_frmsizeenum>(74);
    pub const VIDIOC_ENUM_FRAMEINTERVALS: u32 = iowr::<v4l2_frmivalenum>(75);

    // Sizes/offsets from the kernel UAPI headers (pahole on x86_64 / aarch64).
    const _: () = {
        assert!(size_of::<v4l2_capability>() == 104);
        assert!(size_of::<v4l2_fmtdesc>() == 64);
        assert!(size_of::<v4l2_frmsizeenum>() == 44);
        assert!(offset_of!(v4l2_frmsizeenum, reserved) == 36);
        assert!(size_of::<v4l2_frmivalenum>() == 52);
        assert!(offset_of!(v4l2_frmivalenum, reserved) == 44);
        assert!(size_of::<v4l2_pix_format>() == 48);
        assert!(size_of::<v4l2_captureparm>() == 40);
        assert!(size_of::<v4l2_streamparm>() == 204);
        assert!(size_of::<v4l2_requestbuffers>() == 20);
        assert!(size_of::<v4l2_timecode>() == 16);
    };
    #[cfg(target_pointer_width = "64")]
    const _: () = {
        assert!(size_of::<v4l2_format>() == 208);
        assert!(offset_of!(v4l2_format, fmt) == 8);
        assert!(size_of::<v4l2_buffer>() == 88);
        assert!(offset_of!(v4l2_buffer, timestamp) == 24);
        assert!(offset_of!(v4l2_buffer, timecode) == 40);
        assert!(offset_of!(v4l2_buffer, sequence) == 56);
        assert!(offset_of!(v4l2_buffer, memory) == 60);
        assert!(offset_of!(v4l2_buffer, m) == 64);
        assert!(offset_of!(v4l2_buffer, length) == 72);
        assert!(offset_of!(v4l2_buffer, request_fd) == 80);
        // Values from <linux/videodev2.h> as compiled for x86_64/aarch64.
        assert!(VIDIOC_QUERYCAP == 0x8068_5600);
        assert!(VIDIOC_ENUM_FMT == 0xc040_5602);
        assert!(VIDIOC_S_FMT == 0xc0d0_5605);
        assert!(VIDIOC_REQBUFS == 0xc014_5608);
        assert!(VIDIOC_QUERYBUF == 0xc058_5609);
        assert!(VIDIOC_QBUF == 0xc058_560f);
        assert!(VIDIOC_DQBUF == 0xc058_5611);
        assert!(VIDIOC_STREAMON == 0x4004_5612);
        assert!(VIDIOC_STREAMOFF == 0x4004_5613);
        assert!(VIDIOC_G_PARM == 0xc0cc_5615);
        assert!(VIDIOC_S_PARM == 0xc0cc_5616);
        assert!(VIDIOC_ENUM_FRAMESIZES == 0xc02c_564a);
        assert!(VIDIOC_ENUM_FRAMEINTERVALS == 0xc034_564b);
    };
}

use sys::*;

#[cfg(not(target_pointer_width = "64"))]
compile_error!("nsc-capture's V4L2 struct layouts are only verified for 64-bit Linux targets");

const BUFFER_COUNT: u32 = 4;
const POLL_TIMEOUT_MS: i32 = 100;

fn format_rank(fourcc: u32) -> Option<u32> {
    match fourcc {
        V4L2_PIX_FMT_YUYV => Some(0),
        V4L2_PIX_FMT_NV12 => Some(1),
        V4L2_PIX_FMT_YUV420 => Some(2),
        V4L2_PIX_FMT_MJPEG | V4L2_PIX_FMT_JPEG => Some(3),
        _ => None,
    }
}

fn fourcc_str(f: u32) -> String {
    f.to_le_bytes().iter().map(|&b| if b.is_ascii_graphic() { b as char } else { '?' }).collect()
}

/// ioctl with EINTR retry.
///
/// # Safety
/// `arg` must point to a value of the type the request expects.
unsafe fn xioctl<T>(fd: RawFd, request: u32, arg: *mut T) -> io::Result<()> {
    loop {
        if libc::ioctl(fd, request as libc::Ioctl, arg.cast::<libc::c_void>()) != -1 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::EINTR) {
            return Err(err);
        }
    }
}

fn zeroed<T: Copy>() -> T {
    // SAFETY: only used for the plain-old-data V4L2 structs above, for which all-zero is valid.
    unsafe { std::mem::zeroed() }
}

fn cstr_field(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

fn open_node(path: &Path) -> io::Result<OwnedFd> {
    let c = CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from_raw_os_error(libc::EINVAL))?;
    loop {
        // SAFETY: valid NUL-terminated path; on success we take ownership of the new fd.
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NONBLOCK | libc::O_CLOEXEC) };
        if fd >= 0 {
            return Ok(unsafe { OwnedFd::from_raw_fd(fd) });
        }
        let err = io::Error::last_os_error();
        if err.raw_os_error() != Some(libc::EINTR) {
            return Err(err);
        }
    }
}

fn query_caps(fd: RawFd) -> io::Result<v4l2_capability> {
    let mut cap: v4l2_capability = zeroed();
    unsafe { xioctl(fd, VIDIOC_QUERYCAP, &mut cap)? };
    Ok(cap)
}

fn node_caps(cap: &v4l2_capability) -> u32 {
    if cap.capabilities & V4L2_CAP_DEVICE_CAPS != 0 {
        cap.device_caps
    } else {
        cap.capabilities
    }
}

/// Supported pixel formats the node offers, in enumeration order.
fn supported_formats(fd: RawFd) -> Vec<u32> {
    let mut out = Vec::new();
    for index in 0..64 {
        let mut desc: v4l2_fmtdesc = zeroed();
        desc.index = index;
        desc.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        if unsafe { xioctl(fd, VIDIOC_ENUM_FMT, &mut desc) }.is_err() {
            break;
        }
        if format_rank(desc.pixelformat).is_some() && !out.contains(&desc.pixelformat) {
            out.push(desc.pixelformat);
        }
    }
    out
}

fn is_access_error(e: &io::Error) -> bool {
    matches!(e.raw_os_error(), Some(libc::EACCES) | Some(libc::EPERM))
}

struct Node {
    path: PathBuf,
    card: String,
    bus_info: String,
}

/// `/dev/videoN` nodes that can stream video in a format we convert. The bool is true when
/// at least one node could not be opened because of permissions.
fn scan_nodes() -> (Vec<Node>, bool) {
    let mut paths: Vec<(u32, PathBuf)> = match fs::read_dir("/dev") {
        Ok(rd) => rd
            .flatten()
            .filter_map(|e| {
                let name = e.file_name();
                let n = name.to_str()?.strip_prefix("video")?.parse::<u32>().ok()?;
                Some((n, e.path()))
            })
            .collect(),
        Err(e) => {
            log::warn!("cannot list /dev: {e}");
            return (Vec::new(), false);
        }
    };
    paths.sort();

    let mut denied = false;
    let mut nodes = Vec::new();
    for (_, path) in paths {
        let fd = match open_node(&path) {
            Ok(fd) => fd,
            Err(e) => {
                if is_access_error(&e) {
                    denied = true;
                }
                log::debug!("skipping {}: {e}", path.display());
                continue;
            }
        };
        let cap = match query_caps(fd.as_raw_fd()) {
            Ok(c) => c,
            Err(e) => {
                log::debug!("skipping {}: VIDIOC_QUERYCAP failed: {e}", path.display());
                continue;
            }
        };
        let caps = node_caps(&cap);
        // Metadata-only nodes (UVC exposes one per camera) lack VIDEO_CAPTURE in device_caps.
        if caps & V4L2_CAP_VIDEO_CAPTURE == 0 || caps & V4L2_CAP_STREAMING == 0 {
            continue;
        }
        if supported_formats(fd.as_raw_fd()).is_empty() {
            log::debug!("skipping {}: no supported pixel format", path.display());
            continue;
        }
        nodes.push(Node { path, card: cstr_field(&cap.card), bus_info: cstr_field(&cap.bus_info) });
    }
    (nodes, denied)
}

/// Maps canonical `/dev/videoN` paths to their `/dev/v4l/by-id/...` symlink.
fn by_id_links() -> HashMap<PathBuf, PathBuf> {
    let mut links: Vec<PathBuf> = match fs::read_dir("/dev/v4l/by-id") {
        Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
        Err(_) => return HashMap::new(),
    };
    links.sort();
    let mut map = HashMap::new();
    for link in links {
        if let Ok(target) = fs::canonicalize(&link) {
            map.entry(target).or_insert(link);
        }
    }
    map
}

struct Listed {
    device: CameraDevice,
    path: PathBuf,
}

fn list() -> (Vec<Listed>, bool) {
    let (nodes, denied) = scan_nodes();
    let by_id = by_id_links();
    let mut out = Vec::with_capacity(nodes.len());
    for node in &nodes {
        let canonical = fs::canonicalize(&node.path).unwrap_or_else(|_| node.path.clone());
        let bus_unique = !node.bus_info.is_empty() && nodes.iter().filter(|n| n.bus_info == node.bus_info).count() == 1;
        let id = if let Some(link) = by_id.get(&canonical) {
            link.to_string_lossy().into_owned()
        } else if bus_unique {
            node.bus_info.clone()
        } else {
            node.path.to_string_lossy().into_owned()
        };
        let label = if node.card.is_empty() { node.path.to_string_lossy().into_owned() } else { node.card.clone() };
        let group_id = if node.bus_info.is_empty() { id.clone() } else { node.bus_info.clone() };
        out.push(Listed {
            device: CameraDevice { id, label, group_id, facing_mode: None },
            path: node.path.clone(),
        });
    }
    (out, denied)
}

pub fn enumerate_cameras() -> Result<Vec<CameraDevice>, CaptureError> {
    Ok(list().0.into_iter().map(|l| l.device).collect())
}

fn resolve(device_id: Option<&str>) -> Result<PathBuf, CaptureError> {
    let (listed, denied) = list();
    let found = match device_id.filter(|s| !s.is_empty()) {
        None => listed.first().map(|l| l.path.clone()),
        Some(id) => listed.iter().find(|l| l.device.id == id).map(|l| l.path.clone()).or_else(|| {
            // Also accept a raw node path or any symlink to one.
            let wanted = fs::canonicalize(id).ok()?;
            listed
                .iter()
                .find(|l| fs::canonicalize(&l.path).map(|p| p == wanted).unwrap_or(false))
                .map(|l| l.path.clone())
        }),
    };
    match found {
        Some(p) => Ok(p),
        None if denied => Err(CaptureError::NotAllowed(
            "permission denied opening /dev/video* (is the user in the 'video' group?)".into(),
        )),
        None => Err(CaptureError::NotFound),
    }
}

fn map_err(what: &str, e: io::Error) -> CaptureError {
    match e.raw_os_error() {
        Some(libc::EACCES) | Some(libc::EPERM) => CaptureError::NotAllowed(format!("{what}: {e}")),
        Some(libc::ENOENT) | Some(libc::ENODEV) | Some(libc::ENXIO) => CaptureError::NotFound,
        _ => CaptureError::NotReadable(format!("{what}: {e}")),
    }
}

struct Candidate {
    fourcc: u32,
    width: u32,
    height: u32,
    /// Frame interval (seconds per frame) to request with S_PARM, when known.
    interval: Option<v4l2_fract>,
    mode: Mode,
}

fn snap(target: u32, min: u32, max: u32, step: u32) -> u32 {
    let (min, max) = (min.min(max), max.max(min));
    let t = target.clamp(min, max);
    let step = step.max(1);
    let snapped = min + ((t - min) + step / 2) / step * step;
    snapped.min(max)
}

fn fract_fps(f: v4l2_fract) -> Option<f64> {
    (f.numerator > 0 && f.denominator > 0).then(|| f.denominator as f64 / f.numerator as f64)
}

fn intervals(fd: RawFd, fourcc: u32, width: u32, height: u32, target: &Target) -> Vec<v4l2_fract> {
    let mut out = Vec::new();
    for index in 0..64 {
        let mut iv: v4l2_frmivalenum = zeroed();
        iv.index = index;
        iv.pixel_format = fourcc;
        iv.width = width;
        iv.height = height;
        if unsafe { xioctl(fd, VIDIOC_ENUM_FRAMEINTERVALS, &mut iv) }.is_err() {
            break;
        }
        if iv.type_ == V4L2_FRMIVAL_TYPE_DISCRETE {
            out.push(unsafe { iv.u.discrete });
        } else {
            // Continuous / stepwise: request the target rate clamped to the range.
            let sw = unsafe { iv.u.stepwise };
            let max_fps = fract_fps(sw.min).unwrap_or(target.fps);
            let min_fps = fract_fps(sw.max).unwrap_or(target.fps);
            let fps = target.fps.clamp(min_fps.min(max_fps), max_fps.max(min_fps));
            out.push(v4l2_fract { numerator: 1000, denominator: (fps * 1000.0).round().max(1.0) as u32 });
            break;
        }
    }
    out
}

fn candidates(fd: RawFd, formats: &[u32], target: &Target) -> Vec<Candidate> {
    let (hint_w, hint_h) = target.size_hint();
    let mut out = Vec::new();
    for &fourcc in formats {
        let rank = format_rank(fourcc).unwrap_or(u32::MAX);
        let mut sizes = Vec::new();
        for index in 0..256 {
            let mut fse: v4l2_frmsizeenum = zeroed();
            fse.index = index;
            fse.pixel_format = fourcc;
            if unsafe { xioctl(fd, VIDIOC_ENUM_FRAMESIZES, &mut fse) }.is_err() {
                break;
            }
            if fse.type_ == V4L2_FRMSIZE_TYPE_DISCRETE {
                let d = unsafe { fse.u.discrete };
                sizes.push((d.width, d.height));
            } else {
                let s = unsafe { fse.u.stepwise };
                sizes.push((
                    snap(hint_w, s.min_width, s.max_width, s.step_width),
                    snap(hint_h, s.min_height, s.max_height, s.step_height),
                ));
                break;
            }
        }
        if sizes.is_empty() {
            // Driver can't enumerate sizes; let S_FMT adjust the hint.
            sizes.push((hint_w, hint_h));
        }
        for (width, height) in sizes {
            if width == 0 || height == 0 {
                continue;
            }
            let ivs = intervals(fd, fourcc, width, height, target);
            if ivs.is_empty() {
                out.push(Candidate {
                    fourcc,
                    width,
                    height,
                    interval: None,
                    mode: Mode { width, height, fps: target.fps, format_rank: rank },
                });
            }
            for iv in ivs {
                if let Some(fps) = fract_fps(iv) {
                    out.push(Candidate {
                        fourcc,
                        width,
                        height,
                        interval: Some(iv),
                        mode: Mode { width, height, fps, format_rank: rank },
                    });
                }
            }
        }
    }
    out
}

/// The negotiated buffer layout.
#[derive(Clone, Copy, Debug)]
struct Layout {
    fourcc: u32,
    width: u32,
    height: u32,
    bytesperline: u32,
}

struct Mapping {
    ptr: *mut u8,
    len: usize,
}

/// Owns the fd, the mmap'd buffers and the streaming state; tears everything down on drop.
struct Stream {
    fd: OwnedFd,
    buffers: Vec<Mapping>,
    streaming: bool,
}

// SAFETY: the mappings are private to this Stream and only accessed by the thread owning it.
unsafe impl Send for Stream {}

impl Stream {
    fn raw(&self) -> RawFd {
        self.fd.as_raw_fd()
    }

    fn start(fd: OwnedFd) -> Result<Stream, CaptureError> {
        let mut stream = Stream { fd, buffers: Vec::new(), streaming: false };
        let raw = stream.raw();

        let mut req: v4l2_requestbuffers = zeroed();
        req.count = BUFFER_COUNT;
        req.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        req.memory = V4L2_MEMORY_MMAP;
        unsafe { xioctl(raw, VIDIOC_REQBUFS, &mut req) }.map_err(|e| map_err("VIDIOC_REQBUFS", e))?;
        if req.count < 2 {
            return Err(CaptureError::NotReadable(format!("driver granted only {} buffer(s)", req.count)));
        }

        for index in 0..req.count {
            let mut buf: v4l2_buffer = zeroed();
            buf.index = index;
            buf.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
            buf.memory = V4L2_MEMORY_MMAP;
            unsafe { xioctl(raw, VIDIOC_QUERYBUF, &mut buf) }.map_err(|e| map_err("VIDIOC_QUERYBUF", e))?;
            let len = buf.length as usize;
            let offset = unsafe { buf.m.offset };
            // SAFETY: mapping a driver-provided buffer of `len` bytes at `offset`.
            let ptr = unsafe {
                libc::mmap(
                    std::ptr::null_mut(),
                    len,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_SHARED,
                    raw,
                    offset as libc::off_t,
                )
            };
            if ptr == libc::MAP_FAILED {
                return Err(map_err("mmap", io::Error::last_os_error()));
            }
            stream.buffers.push(Mapping { ptr: ptr.cast(), len });
        }

        for index in 0..stream.buffers.len() as u32 {
            let mut buf: v4l2_buffer = zeroed();
            buf.index = index;
            buf.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
            buf.memory = V4L2_MEMORY_MMAP;
            unsafe { xioctl(raw, VIDIOC_QBUF, &mut buf) }.map_err(|e| map_err("VIDIOC_QBUF", e))?;
        }

        let mut ty = V4L2_BUF_TYPE_VIDEO_CAPTURE as i32;
        unsafe { xioctl(raw, VIDIOC_STREAMON, &mut ty) }.map_err(|e| map_err("VIDIOC_STREAMON", e))?;
        stream.streaming = true;
        Ok(stream)
    }

    fn data(&self, index: usize, bytes: usize) -> Option<&[u8]> {
        let m = self.buffers.get(index)?;
        // SAFETY: the buffer is dequeued (owned by us) until we QBUF it again.
        Some(unsafe { std::slice::from_raw_parts(m.ptr, bytes.min(m.len)) })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let raw = self.raw();
        if self.streaming {
            let mut ty = V4L2_BUF_TYPE_VIDEO_CAPTURE as i32;
            if let Err(e) = unsafe { xioctl(raw, VIDIOC_STREAMOFF, &mut ty) } {
                log::debug!("VIDIOC_STREAMOFF: {e}");
            }
        }
        for m in self.buffers.drain(..) {
            unsafe { libc::munmap(m.ptr.cast(), m.len) };
        }
        // Release the driver's buffers (best effort; fails harmlessly after unplug).
        let mut req: v4l2_requestbuffers = zeroed();
        req.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        req.memory = V4L2_MEMORY_MMAP;
        let _ = unsafe { xioctl(raw, VIDIOC_REQBUFS, &mut req) };
        // `fd` closes when dropped.
    }
}

fn configure(fd: RawFd, target: &Target) -> Result<(Layout, f64), CaptureError> {
    let cap = query_caps(fd).map_err(|e| map_err("VIDIOC_QUERYCAP", e))?;
    let caps = node_caps(&cap);
    if caps & V4L2_CAP_VIDEO_CAPTURE == 0 || caps & V4L2_CAP_STREAMING == 0 {
        return Err(CaptureError::NotReadable("device does not support streaming video capture".into()));
    }
    let formats = supported_formats(fd);
    if formats.is_empty() {
        return Err(CaptureError::NotReadable("camera offers no supported pixel format (YUYV/NV12/YU12/MJPEG)".into()));
    }
    let cands = candidates(fd, &formats, target);
    let modes: Vec<Mode> = cands.iter().map(|c| c.mode).collect();
    let best = pick_best(&modes, target)
        .map(|i| &cands[i])
        .ok_or_else(|| CaptureError::NotReadable("camera reported no usable modes".into()))?;
    log::debug!(
        "V4L2: chose {} {}x{} @ {:.2} fps",
        fourcc_str(best.fourcc),
        best.width,
        best.height,
        best.mode.fps
    );

    let mut fmt: v4l2_format = zeroed();
    fmt.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    // Writing Copy fields of a union is safe.
    fmt.fmt.pix.width = best.width;
    fmt.fmt.pix.height = best.height;
    fmt.fmt.pix.pixelformat = best.fourcc;
    fmt.fmt.pix.field = V4L2_FIELD_ANY;
    unsafe { xioctl(fd, VIDIOC_S_FMT, &mut fmt) }.map_err(|e| map_err("VIDIOC_S_FMT", e))?;
    let pix = unsafe { fmt.fmt.pix };
    if format_rank(pix.pixelformat).is_none() || pix.width == 0 || pix.height == 0 {
        return Err(CaptureError::NotReadable(format!(
            "driver switched to unsupported format {} {}x{}",
            fourcc_str(pix.pixelformat),
            pix.width,
            pix.height
        )));
    }
    let layout = Layout { fourcc: pix.pixelformat, width: pix.width, height: pix.height, bytesperline: pix.bytesperline };

    let mut fps = best.mode.fps;
    let mut parm: v4l2_streamparm = zeroed();
    parm.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
    if unsafe { xioctl(fd, VIDIOC_G_PARM, &mut parm) }.is_ok() {
        let capture = unsafe { parm.parm.capture };
        if let (Some(iv), true) = (best.interval, capture.capability & V4L2_CAP_TIMEPERFRAME != 0) {
            parm.parm.capture.timeperframe = iv;
            if let Err(e) = unsafe { xioctl(fd, VIDIOC_S_PARM, &mut parm) } {
                log::debug!("VIDIOC_S_PARM: {e}");
                // Re-read whatever the driver kept.
                parm = zeroed();
                parm.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
                let _ = unsafe { xioctl(fd, VIDIOC_G_PARM, &mut parm) };
            }
        }
        if let Some(actual) = fract_fps(unsafe { parm.parm.capture.timeperframe }) {
            fps = actual;
        }
    }
    Ok((layout, fps))
}

fn convert_frame(layout: &Layout, data: &[u8]) -> Option<I420Frame> {
    let (w, h) = (layout.width, layout.height);
    let (wu, hu) = (w as usize, h as usize);
    let bpl = layout.bytesperline as usize;
    match layout.fourcc {
        V4L2_PIX_FMT_YUYV => convert::yuyv_to_i420(data, bpl.max(wu.div_ceil(2) * 4), w, h),
        V4L2_PIX_FMT_NV12 => {
            let stride = bpl.max(wu);
            let uv = data.get(stride.checked_mul(hu)?..)?;
            convert::nv12_to_i420(data, stride, uv, stride, w, h)
        }
        V4L2_PIX_FMT_YUV420 => {
            let stride = bpl.max(wu);
            // V4L2: chroma bytesperline is half the luma bytesperline for planar 4:2:0.
            let c_stride = stride.div_ceil(2).max(wu.div_ceil(2));
            convert::i420_contiguous_to_packed(data, stride, c_stride, w, h)
        }
        V4L2_PIX_FMT_MJPEG | V4L2_PIX_FMT_JPEG => match convert::mjpeg_to_i420(data) {
            Ok(f) => Some(f),
            Err(e) => {
                log::debug!("dropping corrupt MJPEG frame: {e}");
                None
            }
        },
        _ => None,
    }
}

fn monotonic_now_us() -> i64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec * 1_000_000 + ts.tv_nsec / 1_000
}

fn capture_loop(stream: Stream, layout: Layout, stop: Arc<AtomicBool>, mut on_frame: FrameCallback, on_ended: EndedCallback) {
    let fd = stream.raw();
    let mut last_ts = i64::MIN;
    let mut bad_frames: u32 = 0;
    while !stop.load(Ordering::SeqCst) {
        let mut pfd = libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut pfd, 1, POLL_TIMEOUT_MS) };
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(libc::EINTR) {
                continue;
            }
            log::warn!("camera poll failed, stopping capture: {e}");
            break;
        }
        if r == 0 {
            continue;
        }
        if pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 && pfd.revents & libc::POLLIN == 0 {
            log::info!("camera stream ended (device disconnected?)");
            break;
        }

        let mut buf: v4l2_buffer = zeroed();
        buf.type_ = V4L2_BUF_TYPE_VIDEO_CAPTURE;
        buf.memory = V4L2_MEMORY_MMAP;
        if let Err(e) = unsafe { xioctl(fd, VIDIOC_DQBUF, &mut buf) } {
            if e.raw_os_error() == Some(libc::EAGAIN) {
                continue;
            }
            log::info!("camera stream ended: VIDIOC_DQBUF: {e}");
            break;
        }

        let frame = if buf.flags & V4L2_BUF_FLAG_ERROR != 0 {
            None
        } else {
            let used = if buf.bytesused > 0 { buf.bytesused } else { buf.length } as usize;
            stream.data(buf.index as usize, used).and_then(|d| convert_frame(&layout, d))
        };
        let ts = if buf.flags & V4L2_BUF_FLAG_TIMESTAMP_MASK == V4L2_BUF_FLAG_TIMESTAMP_MONOTONIC
            && (buf.timestamp.tv_sec != 0 || buf.timestamp.tv_usec != 0)
        {
            buf.timestamp.tv_sec as i64 * 1_000_000 + buf.timestamp.tv_usec as i64
        } else {
            monotonic_now_us()
        };

        // Hand the buffer back before running the callback.
        if let Err(e) = unsafe { xioctl(fd, VIDIOC_QBUF, &mut buf) } {
            log::info!("camera stream ended: VIDIOC_QBUF: {e}");
            break;
        }

        match frame {
            Some(mut f) => {
                bad_frames = 0;
                f.timestamp_us = if ts > last_ts { ts } else { last_ts + 1 };
                last_ts = f.timestamp_us;
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                on_frame(f);
            }
            None => {
                bad_frames += 1;
                if bad_frames == 30 {
                    log::warn!("camera produced 30 consecutive unusable frames ({})", fourcc_str(layout.fourcc));
                }
            }
        }
    }
    drop(stream);
    if !stop.load(Ordering::SeqCst) {
        on_ended();
    }
}

pub fn open_camera(
    device_id: Option<&str>,
    constraints: CaptureConstraints,
    on_frame: FrameCallback,
    on_ended: EndedCallback,
) -> Result<Box<dyn CameraSession>, CaptureError> {
    let path = resolve(device_id)?;
    let fd = open_node(&path).map_err(|e| map_err(&format!("open {}", path.display()), e))?;
    let target = Target::from_constraints(&constraints);
    let (layout, fps) = configure(fd.as_raw_fd(), &target)?;
    let stream = Stream::start(fd)?;
    let format = CaptureFormat { width: layout.width, height: layout.height, frame_rate: fps };
    log::info!(
        "V4L2 capture started on {}: {} {}x{} @ {:.2} fps",
        path.display(),
        fourcc_str(layout.fourcc),
        layout.width,
        layout.height,
        fps
    );

    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = stop.clone();
    let thread = std::thread::Builder::new()
        .name("nsc-capture-v4l2".into())
        .spawn(move || capture_loop(stream, layout, thread_stop, on_frame, on_ended))
        .map_err(|e| CaptureError::NotReadable(format!("failed to spawn capture thread: {e}")))?;
    Ok(Box::new(ThreadSession::new(format, stop, thread)))
}
