pub mod document;
pub mod edit;
pub mod interop;
mod pages;
#[cfg(feature = "postprocess")]
mod postprocess;
mod pagetree;
pub mod source;
pub mod table;
pub mod types;
pub mod utils;
pub mod viewer;

pub use pdfium_render::prelude::{PdfColor, PdfPoints};
use std::fmt::{Debug, Formatter};

use crate::document::PdfNativeDocument;
use image::{EncodableLayout, GenericImageView};
use pdfium_render::prelude::*;
use std::io::{Read, Seek};
use std::path::PathBuf;

#[cfg(target_os = "android")]
pub static JVM: std::sync::OnceLock<jni::JavaVM> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
pub struct HotCache {
    pub float_class: jni::objects::GlobalRef,
    pub float_value_id: jni::objects::JMethodID,
    pub pair_class: jni::objects::GlobalRef,
    pub pair_first_id: jni::objects::JFieldID,
    pub pair_second_id: jni::objects::JFieldID,
    pub boolean_class: jni::objects::GlobalRef,
    pub boolean_value_id: jni::objects::JMethodID,
    pub jni_helper_class: jni::objects::GlobalRef,
    pub jni_helper_pair_first_id: jni::objects::JStaticMethodID,
    pub jni_helper_pair_second_id: jni::objects::JStaticMethodID,
}

#[cfg(target_os = "android")]
pub static HOT_THINGS: once_cell::sync::OnceCell<HotCache> = once_cell::sync::OnceCell::new();

#[cfg(target_os = "android")]
pub struct TableCache {
    pub table_class: jni::objects::GlobalRef,
    pub will_draw_page_id: jni::objects::JMethodID,
    pub did_draw_page_id: jni::objects::JMethodID,
    pub will_draw_cell_id: jni::objects::JMethodID,
    pub did_draw_cell_id: jni::objects::JMethodID,
}

#[cfg(target_os = "android")]
pub static TABLE: once_cell::sync::OnceCell<TableCache> = once_cell::sync::OnceCell::new();

pub struct PdfImage {
    pub(crate) pdf: PdfNative,
    pub(crate) image_data: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) format: PdfBitmapFormat,
}

impl Clone for PdfImage {
    fn clone(&self) -> Self {
        let data = self.image_data.clone();
        Self {
            pdf: self.pdf.clone(),
            image_data: data,
            width: self.width,
            height: self.height,
            format: self.format,
        }
    }
}

impl Debug for PdfImage {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdfImage")
            .field("width", &self.width)
            .field("height", &self.width)
            .field("format", &self.format)
            .finish()
    }
}

impl PdfImage {
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    fn rgba_to_bgra(bytes: &[u8]) -> Vec<u8> {
        bytes
            .chunks_exact(4)
            .flat_map(|channels| [channels[2], channels[1], channels[0], channels[3]])
            .collect::<Vec<_>>()
    }
    pub fn new(pdf: &PdfNative, image: image::DynamicImage) -> Result<Self, PdfiumError> {
        let (width, height) = image.dimensions();

        let data = if let Some(image) = image.as_rgba8() {
            PdfImage::rgba_to_bgra(image.as_bytes())
        } else {
            let image = image.to_rgba8();

            PdfImage::rgba_to_bgra(image.as_bytes())
        };

        Ok(Self {
            pdf: pdf.clone(),
            image_data: data,
            width,
            height,
            format: PdfBitmapFormat::BGRA,
        })
    }

    pub fn bitmap(&mut self) -> Result<PdfBitmap<'_>, PdfiumError> {
        PdfBitmap::from_bytes(
            self.width
                .try_into()
                .map_err(|_| PdfiumError::ImageSizeOutOfBounds)?,
            self.height
                .try_into()
                .map_err(|_| PdfiumError::ImageSizeOutOfBounds)?,
            PdfBitmapFormat::BGRA,
            self.image_data.as_mut_slice(),
        )
    }
}

struct SharedPdfium(Pdfium);

// Pdfium holds a raw font-provider pointer; every PDFium call is serialized by its bindings.
unsafe impl Send for SharedPdfium {}
unsafe impl Sync for SharedPdfium {}

// Dropping the last Pdfium destroys the library, so one instance lives for the process.
static PDFIUM: std::sync::OnceLock<SharedPdfium> = std::sync::OnceLock::new();
static PDFIUM_INIT: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

fn shared_pdfium(
    bind: impl FnOnce() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError>,
) -> Result<&'static Pdfium, PdfiumError> {
    if let Some(shared) = PDFIUM.get() {
        return Ok(&shared.0);
    }
    let _init = PDFIUM_INIT.lock();
    if let Some(shared) = PDFIUM.get() {
        return Ok(&shared.0);
    }
    let pdfium = SharedPdfium(Pdfium::new(bind()?));
    Ok(&PDFIUM.get_or_init(|| pdfium).0)
}
static PDFIUM_LOCK: parking_lot::ReentrantMutex<()> = parking_lot::ReentrantMutex::new(());

/// PDFium is not thread-safe. Callers that touch documents from more than one thread must hold
/// this guard around every call; it is reentrant, and the streaming search takes it per page.
pub fn pdfium_guard() -> parking_lot::ReentrantMutexGuard<'static, ()> {
    PDFIUM_LOCK.lock()
}

/// Non-blocking [pdfium_guard], for UI-thread work that can be skipped while another thread
/// holds PDFium.
pub fn try_pdfium_guard() -> Option<parking_lot::ReentrantMutexGuard<'static, ()>> {
    PDFIUM_LOCK.try_lock()
}

#[derive(Debug, Clone, Copy)]
pub struct PdfNative {
    pub(crate) pdf: &'static Pdfium,
}

impl PdfNative {
    pub fn bindings(&self) -> &'static dyn PdfiumLibraryBindings {
        self.pdf.bindings()
    }
}

impl Default for PdfNative {
    fn default() -> Self {
        Self::new()
    }
}

unsafe impl Send for PdfNative {}
unsafe impl Sync for PdfNative {}

#[cfg(target_os = "ios")]
fn bind_default() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError> {
    Pdfium::bind_to_statically_linked_library()
}

#[cfg(target_os = "android")]
fn bind_default() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError> {
    Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./"))
        .or_else(|_| Pdfium::bind_to_system_library())
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn bind_default() -> Result<Box<dyn PdfiumLibraryBindings>, PdfiumError> {
    let mut candidates: Vec<PathBuf> = Vec::with_capacity(3);
    if let Some(path) = std::env::var_os("PDFIUM_LIB_PATH") {
        let path = PathBuf::from(path);
        candidates.push(if path.is_dir() {
            Pdfium::pdfium_platform_library_name_at_path(&path)
        } else {
            path
        });
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
    {
        candidates.push(Pdfium::pdfium_platform_library_name_at_path(&dir));
    }
    candidates.push(Pdfium::pdfium_platform_library_name_at_path("./"));

    for candidate in candidates {
        if candidate.exists() {
            if let Ok(bindings) = Pdfium::bind_to_library(&candidate) {
                return Ok(bindings);
            }
        }
    }
    Pdfium::bind_to_system_library()
}

impl PdfNative {
    /// Panics when PDFium cannot be bound; see [PdfNative::try_new].
    pub fn new() -> Self {
        Self::try_new().expect("unable to bind to PDFium")
    }

    /// Binds PDFium once per process; later calls reuse the bindings.
    ///
    /// Desktop builds look for the shared library at `$PDFIUM_LIB_PATH` (file or directory), next
    /// to the executable, in the working directory, then on the system library path.
    pub fn try_new() -> Result<Self, PdfiumError> {
        shared_pdfium(bind_default).map(|pdf| Self { pdf })
    }

    /// Binds to the PDFium shared library at `path` (file or directory). If PDFium is already
    /// bound, the existing bindings are reused and `path` is ignored.
    #[cfg(not(target_os = "ios"))]
    pub fn with_library_path(path: impl AsRef<std::path::Path>) -> Result<Self, PdfiumError> {
        shared_pdfium(|| {
            let path = path.as_ref();
            if path.is_dir() {
                Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(path))
            } else {
                Pdfium::bind_to_library(path)
            }
        })
        .map(|pdf| Self { pdf })
    }

    /// Copies `data`; prefer [PdfNative::load_from_vec] or [PdfNative::load_from_slice] for large inputs.
    pub fn load_from_bytes(
        &'_ self,
        data: &[u8],
        password: Option<&str>,
    ) -> Result<PdfNativeDocument<'_>, PdfiumError> {
        self.load_from_vec(data.to_vec(), password)
    }

    /// Takes ownership of `data` without copying; PDFium reads from it for the document's lifetime.
    pub fn load_from_vec(
        &'_ self,
        data: Vec<u8>,
        password: Option<&str>,
    ) -> Result<PdfNativeDocument<'_>, PdfiumError> {
        self.pdf
            .load_pdf_from_byte_vec(data, password)
            .map(|doc| PdfNativeDocument::from_loaded(self, doc, None, password))
    }

    /// Zero-copy load: `data` must outlive the returned document.
    pub fn load_from_slice<'b>(
        &'b self,
        data: &'b [u8],
        password: Option<&str>,
    ) -> Result<PdfNativeDocument<'b>, PdfiumError> {
        self.pdf
            .load_pdf_from_byte_slice(data, password)
            .map(|doc| PdfNativeDocument::from_loaded(self, doc, None, password))
    }

    /// Streams from disk: PDFium reads blocks on demand through positional reads, the file is
    /// never fully loaded into memory.
    pub fn load_from_path(
        &'_ self,
        path: &str,
        password: Option<&str>,
    ) -> Result<PdfNativeDocument<'_>, PdfiumError> {
        let path = PathBuf::from(path);
        let file = source::PositionalFile::open(&path).map_err(PdfiumError::IoError)?;
        self.load_from_reader(file, password).map(|mut doc| {
            doc.path_ = Some(path);
            doc
        })
    }

    /// Loads through a custom `FPDF_FILEACCESS` backed by `reader`; only requested blocks are read.
    pub fn load_from_reader<'b, R: Read + Seek + Send + 'b>(
        &'b self,
        reader: R,
        password: Option<&str>,
    ) -> Result<PdfNativeDocument<'b>, PdfiumError> {
        // pdfium-render ties the password to the document lifetime, but it is only read during the
        // load call (copied into a CString).
        let password_ref: Option<&'b str> =
            password.map(|p| unsafe { std::mem::transmute::<&str, &'b str>(p) });
        self.pdf
            .load_pdf_from_reader(reader, password_ref)
            .map(|doc| PdfNativeDocument::from_loaded(self, doc, None, password))
    }
}
