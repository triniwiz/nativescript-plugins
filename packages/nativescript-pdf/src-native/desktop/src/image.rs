use napi::bindgen_prelude::*;
use parking_lot::Mutex;
use pdf_core::PdfImage;

use crate::util::pdf_error;

#[napi(js_name = "NSCPdfImage")]
pub struct NSCPdfImage {
    pub(crate) inner: Mutex<PdfImage>,
}

// PdfImage holds decoded pixels and a handle to the process-wide bindings.
unsafe impl Send for NSCPdfImage {}
unsafe impl Sync for NSCPdfImage {}

fn decode(data: &[u8]) -> Result<image::DynamicImage> {
    image::load_from_memory(data).map_err(|e| Error::from_reason(format!("unable to decode image: {e}")))
}

fn from_rgba(data: Vec<u8>, width: u32, height: u32) -> Result<image::DynamicImage> {
    image::RgbaImage::from_raw(width, height, data)
        .map(image::DynamicImage::ImageRgba8)
        .ok_or_else(|| Error::from_reason("pixel buffer is smaller than width * height * 4"))
}

fn wrap(image: image::DynamicImage) -> Result<NSCPdfImage> {
    let pdf = crate::pdf()?;
    let image = PdfImage::new(pdf, image).map_err(pdf_error)?;
    Ok(NSCPdfImage { inner: Mutex::new(image) })
}

pub struct ImageTask {
    data: Uint8Array,
    size: Option<(u32, u32)>,
}

impl Task for ImageTask {
    type Output = NSCPdfImage;
    type JsValue = NSCPdfImage;

    fn compute(&mut self) -> Result<NSCPdfImage> {
        let image = match self.size {
            Some((w, h)) => from_rgba(self.data.to_vec(), w, h)?,
            None => decode(&self.data)?,
        };
        wrap(image)
    }

    fn resolve(&mut self, _env: Env, output: NSCPdfImage) -> Result<NSCPdfImage> {
        Ok(output)
    }
}

#[napi]
impl NSCPdfImage {
    /// Encoded bytes (PNG, JPEG).
    #[napi(factory)]
    pub fn from_encoded(data: &[u8]) -> Result<Self> {
        wrap(decode(data)?)
    }

    /// Tightly packed RGBA pixels.
    #[napi(factory)]
    pub fn from_rgba(data: &[u8], width: u32, height: u32) -> Result<Self> {
        wrap(from_rgba(data.to_vec(), width, height)?)
    }

    #[napi(ts_return_type = "Promise<NSCPdfImage>")]
    pub fn from_encoded_async(data: Uint8Array) -> AsyncTask<ImageTask> {
        AsyncTask::new(ImageTask { data, size: None })
    }

    #[napi(ts_return_type = "Promise<NSCPdfImage>")]
    pub fn from_rgba_async(data: Uint8Array, width: u32, height: u32) -> AsyncTask<ImageTask> {
        AsyncTask::new(ImageTask { data, size: Some((width, height)) })
    }

    #[napi(getter)]
    pub fn width(&self) -> u32 {
        self.inner.lock().width()
    }

    #[napi(getter)]
    pub fn height(&self) -> u32 {
        self.inner.lock().height()
    }
}
