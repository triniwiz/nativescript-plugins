#![allow(non_snake_case)]

//! UI thread only.

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::core::{IUnknown, Interface, HRESULT};
use windows::Win32::Foundation::{HMODULE, POINT, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Resource, ID3D11Texture2D,
    D3D11_BIND_SHADER_RESOURCE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};

/// WinUI 3's IID, or system XAML's with `xbox`.
#[cfg_attr(not(feature = "xbox"), windows::core::interface("e4cecd6c-f14b-4f46-83c3-8bbda27c6504"))]
#[cfg_attr(feature = "xbox", windows::core::interface("f2e9edc1-d307-4525-9886-0fafaa44163c"))]
unsafe trait ISurfaceImageSourceNative: windows::core::IUnknown {
    fn SetDevice(&self, device: *mut c_void) -> HRESULT;
    fn BeginDraw(&self, update_rect: RECT, surface: *mut *mut c_void, offset: *mut POINT) -> HRESULT;
    fn EndDraw(&self) -> HRESULT;
}

struct Device {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
}

// The context is multithread-protected and D3D11 devices are free-threaded.
unsafe impl Send for Device {}
unsafe impl Sync for Device {}

fn device() -> Option<&'static Device> {
    static DEVICE: OnceLock<Option<Device>> = OnceLock::new();
    DEVICE
        .get_or_init(|| create_device(D3D_DRIVER_TYPE_HARDWARE).or_else(|| create_device(D3D_DRIVER_TYPE_WARP)))
        .as_ref()
}

fn create_device(driver: D3D_DRIVER_TYPE) -> Option<Device> {
    let (mut device, mut context) = (None, None);
    unsafe {
        D3D11CreateDevice(
            None,
            driver,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .ok()?;
    let (device, context) = (device?, context?);
    if let Ok(multithread) = context.cast::<ID3D11Multithread>() {
        let _ = unsafe { multithread.SetMultithreadProtected(true) };
    }
    Some(Device { device, context })
}

struct Upload {
    texture: ID3D11Texture2D,
    width: u32,
    height: u32,
}

fn upload_texture(device: &Device, width: u32, height: u32) -> windows::core::Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut texture = None;
    unsafe { device.device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
    texture.ok_or_else(windows::core::Error::empty)
}

pub struct SurfaceView {
    native: ISurfaceImageSourceNative,
    width: u32,
    height: u32,
    upload: Option<Upload>,
    scratch: Vec<u8>,
}

impl SurfaceView {
    pub fn attach(key: &str, width: u32, height: u32) -> Result<Self, String> {
        let device = device().ok_or("no Direct3D 11 device")?;
        let raw = crate::parse_pointer_key(key).ok_or_else(|| format!("invalid pointer key '{key}'"))? as *mut c_void;
        let attach = || -> windows::core::Result<ISurfaceImageSourceNative> {
            let unknown = unsafe { IUnknown::from_raw_borrowed(&raw) }.ok_or_else(windows::core::Error::empty)?;
            let native: ISurfaceImageSourceNative = unknown.cast()?;
            let dxgi: IDXGIDevice = device.device.cast()?;
            unsafe { native.SetDevice(dxgi.as_raw()) }.ok()?;
            Ok(native)
        };
        let native = attach().map_err(|e| e.message())?;
        Ok(Self { native, width, height, upload: None, scratch: Vec::new() })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// `Ok(false)` when the frame's size differs from the source's.
    pub fn present(&mut self, width: u32, height: u32, rgba: &[u8], mirror: bool) -> Result<bool, String> {
        if width != self.width || height != self.height || width == 0 || height == 0 {
            return Ok(false);
        }
        if rgba.len() < width as usize * height as usize * 4 {
            return Err("frame buffer too small".into());
        }
        let device = device().ok_or("no Direct3D 11 device")?;
        crate::copy_rgba(rgba, width, height, mirror, true, &mut self.scratch);

        if self.upload.as_ref().is_none_or(|u| u.width != width || u.height != height) {
            let texture = upload_texture(device, width, height).map_err(|e| e.message())?;
            self.upload = Some(Upload { texture, width, height });
        }
        let upload = self.upload.as_ref().expect("upload texture");
        unsafe {
            device.context.UpdateSubresource(&upload.texture, 0, None, self.scratch.as_ptr() as *const c_void, width * 4, 0);
        }

        let rect = RECT { left: 0, top: 0, right: width as i32, bottom: height as i32 };
        let mut surface = std::ptr::null_mut();
        let mut offset = POINT::default();
        unsafe { self.native.BeginDraw(rect, &mut surface, &mut offset) }.ok().map_err(|e| e.message())?;
        // The update rectangle lives in XAML's atlas at `offset`.
        let copied = unsafe { IDXGISurface::from_raw(surface) }.cast::<ID3D11Resource>().map(|target| unsafe {
            device.context.CopySubresourceRegion(
                &target,
                0,
                offset.x.max(0) as u32,
                offset.y.max(0) as u32,
                0,
                &upload.texture,
                0,
                None,
            )
        });
        let ended = unsafe { self.native.EndDraw() }.ok();
        copied.and(ended).map_err(|e| e.message())?;
        Ok(true)
    }
}
