//! Camera capture: V4L2 on Linux, Media Foundation on Windows, a stub elsewhere and on Xbox.

#![cfg_attr(not(any(test, target_os = "linux", all(target_os = "windows", not(feature = "xbox")))), allow(dead_code))]

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraDevice {
    pub id: String,
    pub label: String,
    pub group_id: String,
    pub facing_mode: Option<String>,
}

/// Ideal values: the closest supported mode is picked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CaptureConstraints {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub frame_rate: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaptureFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: f64,
}

/// Tightly packed I420.
pub struct I420Frame {
    pub width: u32,
    pub height: u32,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    /// Monotonic.
    pub timestamp_us: i64,
}

pub type FrameCallback = Box<dyn FnMut(I420Frame) + Send + 'static>;

/// Called on the capture thread when capture stops on its own (not after `stop`). Must not call `stop`.
pub type EndedCallback = Box<dyn FnOnce() + Send + 'static>;

/// Dropping must stop capture and join the capture thread.
pub trait CameraSession: Send {
    fn format(&self) -> CaptureFormat;
    /// Idempotent; no frames after it returns.
    fn stop(&mut self);
}

#[derive(Debug)]
pub enum CaptureError {
    NotSupported,
    NotFound,
    NotAllowed(String),
    NotReadable(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::NotSupported => write!(f, "NotSupportedError: camera capture is not supported on this platform"),
            CaptureError::NotFound => write!(f, "NotFoundError: requested camera not found"),
            CaptureError::NotAllowed(m) => write!(f, "NotAllowedError: {m}"),
            CaptureError::NotReadable(m) => write!(f, "NotReadableError: {m}"),
        }
    }
}

impl std::error::Error for CaptureError {}

mod common;
mod convert;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as backend;

// Not on Xbox: MFEnumDeviceSources/MFCreateDeviceSource aren't in the UWP API set.
#[cfg(all(target_os = "windows", not(feature = "xbox")))]
mod windows;
#[cfg(all(target_os = "windows", not(feature = "xbox")))]
use windows as backend;

#[cfg(not(any(target_os = "linux", all(target_os = "windows", not(feature = "xbox")))))]
mod backend {
    use super::*;

    pub fn enumerate_cameras() -> Result<Vec<CameraDevice>, CaptureError> {
        Ok(Vec::new())
    }

    pub fn open_camera(
        _device_id: Option<&str>,
        _constraints: CaptureConstraints,
        _on_frame: FrameCallback,
        _on_ended: EndedCallback,
    ) -> Result<Box<dyn CameraSession>, CaptureError> {
        Err(CaptureError::NotSupported)
    }
}

/// Never prompts for permission.
pub fn enumerate_cameras() -> Result<Vec<CameraDevice>, CaptureError> {
    backend::enumerate_cameras()
}

pub fn open_camera(
    device_id: Option<&str>,
    constraints: CaptureConstraints,
    on_frame: FrameCallback,
    on_ended: EndedCallback,
) -> Result<Box<dyn CameraSession>, CaptureError> {
    backend::open_camera(device_id, constraints, on_frame, on_ended)
}
