#![allow(non_snake_case)]

//! UI thread only.

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::core::{IUnknown, Interface, HRESULT};
use windows::Win32::Foundation::{HMODULE, POINT, RECT};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Multithread, ID3D11Resource, ID3D11Texture2D,
    ID3D11VideoContext, ID3D11VideoDevice, ID3D11VideoProcessor, ID3D11VideoProcessorEnumerator,
    ID3D11VideoProcessorOutputView, D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_COLOR_SPACE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_STREAM,
    D3D11_VIDEO_USAGE_OPTIMAL_SPEED, D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_RATIONAL, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{IDXGIDevice, IDXGISurface};

/// WinUI 3's IID, or system XAML's with `xbox`.
#[cfg_attr(not(feature = "xbox"), windows::core::interface("e4cecd6c-f14b-4f46-83c3-8bbda27c6504"))]
#[cfg_attr(feature = "xbox", windows::core::interface("f2e9edc1-d307-4525-9886-0fafaa44163c"))]
unsafe trait ISurfaceImageSourceNative: windows::core::IUnknown {
    fn SetDevice(&self, device: *mut c_void) -> HRESULT;
    fn BeginDraw(&self, update_rect: RECT, surface: *mut *mut c_void, offset: *mut POINT) -> HRESULT;
    fn EndDraw(&self) -> HRESULT;
}

#[derive(Clone)]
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

pub struct Picture {
    pub texture: *mut c_void,
    pub bt709: bool,
    pub full_range: bool,
}

struct Converter {
    video: ID3D11VideoDevice,
    context: ID3D11VideoContext,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    target: ID3D11Texture2D,
    output: ID3D11VideoProcessorOutputView,
}

impl Converter {
    fn new(device: &Device, width: u32, height: u32) -> windows::core::Result<Self> {
        let video: ID3D11VideoDevice = device.device.cast()?;
        let context: ID3D11VideoContext = device.context.cast()?;
        let rate = DXGI_RATIONAL { Numerator: 60, Denominator: 1 };
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: width,
            InputHeight: height,
            OutputFrameRate: rate,
            OutputWidth: width,
            OutputHeight: height,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
        };
        let enumerator = unsafe { video.CreateVideoProcessorEnumerator(&content) }?;
        let processor = unsafe { video.CreateVideoProcessor(&enumerator, 0) }?;
        let target = bgra_texture(device, width, height, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0)?;
        let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let mut output = None;
        unsafe {
            video.CreateVideoProcessorOutputView(&target, &enumerator, &desc, Some(&mut output))?;
            context.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        }
        let output = output.ok_or_else(windows::core::Error::empty)?;
        Ok(Self { video, context, enumerator, processor, target, output })
    }

    fn convert(&self, texture: &ID3D11Texture2D, picture: &Picture, size: RECT) -> windows::core::Result<()> {
        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        let mut input = None;
        unsafe {
            self.video.CreateVideoProcessorInputView(texture, &self.enumerator, &desc, Some(&mut input))?;
            self.context.VideoProcessorSetStreamColorSpace(&self.processor, 0, &color_space(picture));
            self.context.VideoProcessorSetStreamSourceRect(&self.processor, 0, true, Some(&size));
        }
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: std::mem::ManuallyDrop::new(input),
            ..Default::default()
        };
        let result =
            unsafe { self.context.VideoProcessorBlt(&self.processor, &self.output, 0, std::slice::from_ref(&stream)) };
        unsafe { std::mem::ManuallyDrop::drop(&mut stream.pInputSurface) };
        result
    }
}

fn color_space(picture: &Picture) -> D3D11_VIDEO_PROCESSOR_COLOR_SPACE {
    const YCBCR_BT709: u32 = 1 << 2;
    const RANGE_16_235: u32 = 1 << 4;
    const RANGE_0_255: u32 = 2 << 4;
    let matrix = if picture.bt709 { YCBCR_BT709 } else { 0 };
    let range = if picture.full_range { RANGE_0_255 } else { RANGE_16_235 };
    D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: matrix | range }
}

struct Upload {
    texture: ID3D11Texture2D,
    width: u32,
    height: u32,
}

fn bgra_texture(device: &Device, width: u32, height: u32, bind: i32) -> windows::core::Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: bind as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut texture = None;
    unsafe { device.device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
    texture.ok_or_else(windows::core::Error::empty)
}

pub struct SurfaceView {
    native: ISurfaceImageSourceNative,
    device: Device,
    converter: Option<Converter>,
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
            Ok(native)
        };
        let native = attach().map_err(|e| e.message())?;
        let mut view = Self {
            native,
            device: device.clone(),
            converter: None,
            width,
            height,
            upload: None,
            scratch: Vec::new(),
        };
        view.use_device(device.clone()).map_err(|e| e.message())?;
        Ok(view)
    }

    fn use_device(&mut self, device: Device) -> windows::core::Result<()> {
        let dxgi: IDXGIDevice = device.device.cast()?;
        unsafe { self.native.SetDevice(dxgi.as_raw()) }.ok()?;
        self.device = device;
        self.converter = None;
        self.upload = None;
        Ok(())
    }

    pub fn present_picture(&mut self, width: u32, height: u32, picture: &Picture) -> Result<bool, String> {
        if width != self.width || height != self.height || width == 0 || height == 0 {
            return Ok(false);
        }
        self.draw_picture(picture).map_err(|e| e.message())?;
        self.upload = None;
        self.scratch = Vec::new();
        Ok(true)
    }

    fn draw_picture(&mut self, picture: &Picture) -> windows::core::Result<()> {
        let texture = unsafe { ID3D11Texture2D::from_raw_borrowed(&picture.texture) }
            .ok_or_else(windows::core::Error::empty)?;
        let owner = unsafe { texture.GetDevice() }?;
        if owner != self.device.device {
            let context = unsafe { owner.GetImmediateContext() }?;
            self.use_device(Device { device: owner, context })?;
        }
        if self.converter.is_none() {
            self.converter = Some(Converter::new(&self.device, self.width, self.height)?);
        }
        let converter = self.converter.as_ref().expect("converter");
        let size = RECT { left: 0, top: 0, right: self.width as i32, bottom: self.height as i32 };
        converter.convert(texture, picture, size)?;
        self.draw(&converter.target)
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
        if unsafe { self.device.device.GetDeviceRemovedReason() }.is_err() {
            let device = create_device(D3D_DRIVER_TYPE_HARDWARE)
                .or_else(|| create_device(D3D_DRIVER_TYPE_WARP))
                .ok_or("no Direct3D 11 device")?;
            self.use_device(device).map_err(|e| e.message())?;
        }
        crate::copy_rgba(rgba, width, height, mirror, true, &mut self.scratch);

        if self.upload.as_ref().is_none_or(|u| u.width != width || u.height != height) {
            let texture = bgra_texture(&self.device, width, height, D3D11_BIND_SHADER_RESOURCE.0).map_err(|e| e.message())?;
            self.upload = Some(Upload { texture, width, height });
        }
        let upload = self.upload.as_ref().expect("upload texture");
        unsafe {
            self.device.context.UpdateSubresource(&upload.texture, 0, None, self.scratch.as_ptr() as *const c_void, width * 4, 0);
        }
        self.draw(&upload.texture).map_err(|e| e.message())?;
        Ok(true)
    }

    fn draw(&self, source: &ID3D11Texture2D) -> windows::core::Result<()> {
        let rect = RECT { left: 0, top: 0, right: self.width as i32, bottom: self.height as i32 };
        let mut surface = std::ptr::null_mut();
        let mut offset = POINT::default();
        unsafe { self.native.BeginDraw(rect, &mut surface, &mut offset) }.ok()?;
        // The update rectangle lives in XAML's atlas at `offset`.
        let copied = unsafe { IDXGISurface::from_raw(surface) }.cast::<ID3D11Resource>().map(|target| unsafe {
            self.device.context.CopySubresourceRegion(
                &target,
                0,
                offset.x.max(0) as u32,
                offset.y.max(0) as u32,
                0,
                source,
                0,
                None,
            )
        });
        let ended = unsafe { self.native.EndDraw() }.ok();
        copied.and(ended)
    }
}
