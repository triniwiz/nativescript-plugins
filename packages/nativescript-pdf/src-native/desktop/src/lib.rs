//! `pdf.node` for NativeScript Linux and Windows: the PDFDocument API and the PDFView renderer.

#[macro_use]
extern crate napi_derive;

mod document;
mod events;
mod image;
mod search;
mod shared;
mod table;
mod util;
mod viewer;

use std::path::PathBuf;
use std::sync::OnceLock;

use napi::bindgen_prelude::*;
use pdf_core::PdfNative;

static PDF: OnceLock<PdfNative> = OnceLock::new();
static BIND: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

#[cfg(unix)]
fn module_dir() -> Option<PathBuf> {
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    let address = module_dir as *const libc::c_void;
    if unsafe { libc::dladdr(address, &mut info) } == 0 || info.dli_fname.is_null() {
        return None;
    }
    let path = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) };
    PathBuf::from(path.to_string_lossy().into_owned()).parent().map(PathBuf::from)
}

#[cfg(windows)]
fn module_dir() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{
        GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
        GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    };
    let mut module = HMODULE::default();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            windows::core::PCWSTR(module_dir as *const u16),
            &mut module,
        )
        .ok()?;
    }
    let mut buffer = vec![0u16; 1024];
    let len = unsafe { GetModuleFileNameW(Some(module), &mut buffer) } as usize;
    if len == 0 {
        return None;
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len]));
    path.parent().map(PathBuf::from)
}

fn bind(library_path: Option<&str>) -> Result<&'static PdfNative> {
    if let Some(pdf) = PDF.get() {
        return Ok(pdf);
    }
    let _lock = BIND.lock();
    if let Some(pdf) = PDF.get() {
        return Ok(pdf);
    }
    let _guard = pdf_core::pdfium_guard();
    let bound = match library_path {
        Some(path) => PdfNative::with_library_path(path),
        None => module_dir()
            .and_then(|dir| PdfNative::with_library_path(dir).ok())
            .map(Ok)
            .unwrap_or_else(PdfNative::try_new),
    };
    let pdf = bound.map_err(|e| Error::from_reason(format!("unable to load PDFium: {e:?}")))?;
    Ok(PDF.get_or_init(|| pdf))
}

pub(crate) fn pdf() -> Result<&'static PdfNative> {
    bind(None)
}

/// Binds PDFium from `libraryPath` (the shared library or its directory). Optional: by default
/// the library is loaded from the directory holding pdf.node, then the system search path.
#[napi]
pub fn init(library_path: Option<String>) -> Result<()> {
    bind(library_path.as_deref()).map(|_| ())
}

#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
