//! Linux: a GtkPicture fed from the render thread. Windows/Xbox: JS calls `present()` on `frame`
//! events, since XAML surfaces may only be drawn on the UI thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use nsc_view::ObjectFit;
use parking_lot::Mutex;

use crate::renderer::RendererShared;
#[cfg(target_os = "windows")]
use crate::renderer::Pixels;

#[derive(Default)]
pub(crate) struct ViewShared {
    pub mirror: AtomicBool,
    pub fit: Mutex<ObjectFit>,
    #[cfg(target_os = "linux")]
    pub sink: Mutex<Option<nsc_view::gtk::FrameSink>>,
    #[cfg(target_os = "windows")]
    pub gpu: AtomicBool,
}

#[cfg(target_os = "windows")]
impl ViewShared {
    pub fn draws_gpu_frames(&self) -> bool {
        self.gpu.load(Ordering::Relaxed) && !self.mirror.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub(crate) struct ViewOwner {
    #[cfg(target_os = "linux")]
    pub picture: Option<nsc_view::gtk::PictureView>,
    #[cfg(target_os = "windows")]
    pub surface: Option<nsc_view::xaml::SurfaceView>,
}

pub(crate) fn on_frame(shared: &Arc<RendererShared>) {
    #[cfg(target_os = "linux")]
    {
        let sink = shared.view.sink.lock().clone();
        if let Some(sink) = sink {
            let mut latest = shared.frame.lock();
            let rgba = latest.rgba();
            if !rgba.is_empty() {
                let frame = nsc_view::gtk::Frame { width: latest.width, height: latest.height, rgba };
                drop(latest);
                sink.push(frame);
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = shared;
}

pub(crate) fn widget(shared: &Arc<RendererShared>, owner: &mut ViewOwner) -> usize {
    #[cfg(target_os = "linux")]
    {
        if owner.picture.is_none() {
            let Some(picture) = nsc_view::gtk::PictureView::new() else { return 0 };
            picture.set_mirror(shared.view.mirror.load(Ordering::Relaxed));
            picture.set_object_fit(*shared.view.fit.lock());
            *shared.view.sink.lock() = Some(picture.sink());
            owner.picture = Some(picture);
            on_frame(shared);
        }
        owner.picture.as_ref().map_or(0, |p| p.widget())
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (shared, owner);
        0
    }
}

pub(crate) fn set_mirror(shared: &Arc<RendererShared>, owner: &ViewOwner, mirror: bool) {
    shared.view.mirror.store(mirror, Ordering::Relaxed);
    #[cfg(target_os = "linux")]
    if let Some(picture) = owner.picture.as_ref() {
        picture.set_mirror(mirror);
        on_frame(shared);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = owner;
}

pub(crate) fn set_object_fit(shared: &Arc<RendererShared>, owner: &ViewOwner, fit: ObjectFit) {
    *shared.view.fit.lock() = fit;
    #[cfg(target_os = "linux")]
    if let Some(picture) = owner.picture.as_ref() {
        picture.set_object_fit(fit);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = owner;
}

pub(crate) fn attach_surface(shared: &RendererShared, owner: &mut ViewOwner, key: &str, width: u32, height: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        owner.surface = None;
        owner.surface = Some(nsc_view::xaml::SurfaceView::attach(key, width, height)?);
        shared.view.gpu.store(true, Ordering::Relaxed);
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (shared, owner, key, width, height);
        Err("SurfaceImageSource views are only available on Windows and Xbox".into())
    }
}

pub(crate) fn detach_surface(shared: &RendererShared, owner: &mut ViewOwner) {
    #[cfg(target_os = "windows")]
    {
        shared.view.gpu.store(false, Ordering::Relaxed);
        owner.surface = None;
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (shared, owner);
}

pub(crate) fn present(shared: &Arc<RendererShared>, owner: &mut ViewOwner) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        let Some(surface) = owner.surface.as_mut() else { return Ok(false) };
        let mirror = shared.view.mirror.load(Ordering::Relaxed);
        let (width, height, pixels) = {
            let latest = shared.frame.lock();
            (latest.width, latest.height, latest.pixels.clone())
        };
        if let Pixels::Gpu(buffer) = &pixels {
            if let Some(picture) = buffer.as_native().and_then(|b| b.get_d3d11_picture()).filter(|_| !mirror) {
                let picture = nsc_view::xaml::Picture {
                    texture: picture.texture,
                    bt709: picture.bt709,
                    full_range: picture.full_range,
                };
                match surface.present_picture(width, height, &picture) {
                    Ok(drawn) => return Ok(drawn),
                    Err(e) => {
                        log::warn!("drawing on the CPU instead: {e}");
                        shared.view.gpu.store(false, Ordering::Relaxed);
                    }
                }
            }
        }
        let rgba = match pixels {
            Pixels::Rgba(rgba) => rgba,
            Pixels::Gpu(_) => {
                let mut latest = shared.frame.lock();
                if (latest.width, latest.height) != (width, height) {
                    return Ok(false);
                }
                latest.rgba()
            }
        };
        if rgba.is_empty() {
            return Ok(false);
        }
        surface.present(width, height, &rgba, mirror)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (shared, owner);
        Ok(false)
    }
}
