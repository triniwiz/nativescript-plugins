//! Backend-independent pieces: native mode selection and the capture-thread session.

#![cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

use crate::{CameraSession, CaptureConstraints, CaptureFormat};

pub(crate) const DEFAULT_WIDTH: u32 = 640;
pub(crate) const DEFAULT_HEIGHT: u32 = 480;
pub(crate) const DEFAULT_FPS: f64 = 30.0;

/// A native mode offered by a device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mode {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Pixel format preference, 0 = best. Only breaks ties.
    pub format_rank: u32,
}

/// What the constraints ask for, with W3C-ish defaults (640x480@30) when nothing is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Target {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: f64,
}

impl Target {
    pub fn from_constraints(c: &CaptureConstraints) -> Self {
        let (width, height) = match (c.width.filter(|&w| w > 0), c.height.filter(|&h| h > 0)) {
            (None, None) => (Some(DEFAULT_WIDTH), Some(DEFAULT_HEIGHT)),
            other => other,
        };
        let fps = c.frame_rate.filter(|f| f.is_finite() && *f > 0.0).unwrap_or(DEFAULT_FPS);
        Target { width, height, fps }
    }

    /// Concrete size to request from devices that accept a continuous range.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn size_hint(&self) -> (u32, u32) {
        match (self.width, self.height) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, (w * 3 / 4).max(1)),
            (None, Some(h)) => ((h * 4 / 3).max(1), h),
            (None, None) => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
        }
    }
}

/// W3C fitness distance for a numeric ideal: |actual - ideal| / max(|actual|, |ideal|).
fn fitness(actual: f64, ideal: f64) -> f64 {
    let m = actual.abs().max(ideal.abs());
    if m == 0.0 {
        0.0
    } else {
        (actual - ideal).abs() / m
    }
}

fn cost(m: &Mode, t: &Target) -> f64 {
    let mut c = 0.0;
    if let Some(w) = t.width {
        c += fitness(m.width as f64, w as f64);
    }
    if let Some(h) = t.height {
        c += fitness(m.height as f64, h as f64);
    }
    c + fitness(m.fps, t.fps)
}

/// Index of the mode closest to the target. Ties go to the preferred pixel format, then to
/// the higher frame rate.
pub(crate) fn pick_best(modes: &[Mode], target: &Target) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (i, m) in modes.iter().enumerate() {
        let c = cost(m, target);
        let better = match best {
            None => true,
            Some((bi, bc)) => {
                let b = &modes[bi];
                if (c - bc).abs() > 1e-9 {
                    c < bc
                } else if m.format_rank != b.format_rank {
                    m.format_rank < b.format_rank
                } else {
                    m.fps > b.fps
                }
            }
        };
        if better {
            best = Some((i, c));
        }
    }
    best.map(|(i, _)| i)
}

/// A session backed by one capture thread that polls `stop` between frames.
pub(crate) struct ThreadSession {
    format: CaptureFormat,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ThreadSession {
    pub fn new(format: CaptureFormat, stop: Arc<AtomicBool>, thread: JoinHandle<()>) -> Self {
        ThreadSession { format, stop, thread: Some(thread) }
    }
}

impl CameraSession for ThreadSession {
    fn format(&self) -> CaptureFormat {
        self.format
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            if thread.thread().id() == std::thread::current().id() {
                // Called from inside the frame callback: the loop sees the flag as soon as the
                // callback returns and no further frames are delivered. Joining here would deadlock.
                return;
            }
            if thread.join().is_err() {
                log::warn!("camera capture thread panicked");
            }
        }
    }
}

impl Drop for ThreadSession {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(width: u32, height: u32, fps: f64, format_rank: u32) -> Mode {
        Mode { width, height, fps, format_rank }
    }

    #[test]
    fn defaults_to_vga_30() {
        let t = Target::from_constraints(&CaptureConstraints::default());
        let modes = [m(1920, 1080, 30.0, 0), m(640, 480, 30.0, 0), m(640, 480, 15.0, 0), m(320, 240, 30.0, 0)];
        assert_eq!(pick_best(&modes, &t), Some(1));
    }

    #[test]
    fn prefers_format_rank_on_tie_and_fps_over_slow_raw() {
        let t = Target::from_constraints(&CaptureConstraints { width: Some(1920), height: Some(1080), frame_rate: Some(30.0) });
        // YUYV 1080p only at 5 fps vs MJPEG 1080p30: MJPEG wins on frame rate.
        let modes = [m(1920, 1080, 5.0, 0), m(1920, 1080, 30.0, 3)];
        assert_eq!(pick_best(&modes, &t), Some(1));
        // Same mode in two formats: better rank wins.
        let modes = [m(1920, 1080, 30.0, 3), m(1920, 1080, 30.0, 0)];
        assert_eq!(pick_best(&modes, &t), Some(1));
    }

    #[test]
    fn width_only_ignores_height() {
        let t = Target::from_constraints(&CaptureConstraints { width: Some(1280), height: None, frame_rate: None });
        assert_eq!(t.height, None);
        assert_eq!(t.size_hint(), (1280, 960));
        let modes = [m(640, 480, 30.0, 0), m(1280, 720, 30.0, 0), m(1920, 1080, 30.0, 0)];
        assert_eq!(pick_best(&modes, &t), Some(1));
    }

    #[test]
    fn empty_and_invalid() {
        let t = Target::from_constraints(&CaptureConstraints { width: Some(0), height: None, frame_rate: Some(f64::NAN) });
        assert_eq!(t, Target { width: Some(640), height: Some(480), fps: 30.0 });
        assert_eq!(pick_best(&[], &t), None);
    }
}
