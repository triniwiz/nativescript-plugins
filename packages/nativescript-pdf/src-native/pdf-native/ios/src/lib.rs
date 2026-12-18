mod document;
mod reader;

use crate::document::CPdfNativeDocument;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{class, msg_send};
use objc2_foundation::NSData;
use pdf_core::table::PdfNativeCellRenderInfoContent;
use pdf_core::PdfNative;
use std::ffi::{c_char, CStr, CString};
use std::ops::Deref;

pub struct NSCPdfInfo(Retained<NSObject>);

impl NSCPdfInfo {
    pub fn new(width: u32, height: u32, data: Retained<NSData>) -> Self {
        unsafe {
            let instance: *mut NSObject = msg_send![class!(NSCPdfInfo), alloc];
            let width: usize = width as usize;
            let height: usize = height as usize;

            let instance: *mut NSObject =
                msg_send![instance, initWithWidth: width, height:height, data: &*data];
            let id = Retained::from_raw(instance).unwrap();
            Self(id)
        }
    }
}

impl Deref for NSCPdfInfo {
    type Target = NSObject;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

pub struct CPdfNative(PdfNative);
#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_init() -> *mut CPdfNative {
    let _guard = pdf_core::pdfium_guard();
    Box::into_raw(Box::new(CPdfNative(PdfNative::new())))
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_release(instance: *mut CPdfNative) {
    let _guard = pdf_core::pdfium_guard();
    if instance.is_null() {
        return;
    }
    unsafe {
        let _ = Box::from_raw(instance);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_string_release(string: *const c_char) {
    if string.is_null() {
        return;
    }
    unsafe {
        let _ = CString::from_raw(string as *mut c_char);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_load_from_path(
    instance: *mut CPdfNative,
    path: *const c_char,
    password: *const c_char,
) -> *mut CPdfNativeDocument {
    let _guard = pdf_core::pdfium_guard();
    unsafe {
        if instance.is_null() || path.is_null() {
            return 0 as _;
        }
        let instance = &*(instance);
        let password = if !password.is_null() {
            Some(CStr::from_ptr(password).to_string_lossy())
        } else {
            None
        };

        let path = CStr::from_ptr(path);
        let path = path.to_string_lossy();
        instance
            .0
            .load_from_path(path.as_ref(), password.as_deref())
            .and_then(|document| Ok(Box::into_raw(Box::new(CPdfNativeDocument(document)))))
            .unwrap_or_else(|_| 0 as *mut _)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_load_from_bytes(
    instance: *mut CPdfNative,
    buffer: *const u8,
    size: usize,
    password: *const c_char,
) -> *mut CPdfNativeDocument {
    let _guard = pdf_core::pdfium_guard();
    unsafe {
        if instance.is_null() || buffer.is_null() || size == 0 {
            return 0 as _;
        }
        let instance = &*(instance);
        let password = if !password.is_null() {
            Some(CStr::from_ptr(password).to_string_lossy())
        } else {
            None
        };
        let slice = std::slice::from_raw_parts(buffer, size);

        instance
            .0
            .load_from_bytes(slice, password.as_deref())
            .map(|document| Box::into_raw(Box::new(CPdfNativeDocument(document))))
            .unwrap_or(0 as _)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_cell_render_info_get_content(
    instance: *const pdf_core::table::PdfNativeCellRenderInfo
) -> *const c_char {
    unsafe {
        if instance.is_null() {
            return 0 as _;
        }
        let instance = &*(instance);

        let content = instance.get_content();

        content.as_ptr()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_cell_render_info_set_content(
    instance: *mut pdf_core::table::PdfNativeCellRenderInfo,
    content: *const c_char,
) {
    let Some(instance) = (unsafe { instance.as_mut() }) else {
        return;
    };
    // Copied before the old value is freed: `content` may come from get_content.
    let info_content = if content.is_null() {
        PdfNativeCellRenderInfoContent::empty()
    } else {
        PdfNativeCellRenderInfoContent::new(&unsafe { CStr::from_ptr(content) }.to_string_lossy())
    };
    instance.replace_content(info_content);
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_cell_render_info_create_borrowed(
    content: *const c_char,
) -> *mut PdfNativeCellRenderInfoContent {
    unsafe {
        let info_content = if !content.is_null() {
            PdfNativeCellRenderInfoContent::new_borrowed(content)
        } else {
            PdfNativeCellRenderInfoContent::empty()
        };
        Box::into_raw(Box::new(info_content))
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn pdf_native_cell_render_info_create_owned(
    content: *const c_char,
) -> *mut PdfNativeCellRenderInfoContent {
    unsafe {
        let info_content = if !content.is_null() {
            let content = CStr::from_ptr(content);
            let content = content.to_string_lossy();
            PdfNativeCellRenderInfoContent::new(content.as_ref())
        } else {
            PdfNativeCellRenderInfoContent::empty()
        };
        Box::into_raw(Box::new(info_content))
    }
}
