use napi::bindgen_prelude::*;
use pdf_core::document::{PdfNativePaperSize, PdfNativeStandardPaperSize, PdfNativeStyle, PdfNativeUnit};
use pdf_core::types::{PdfNativeLink, PdfNativeLinkTarget, PdfNativeRect};

pub(crate) fn pdf_error(error: impl std::fmt::Debug) -> Error {
    Error::from_reason(format!("{error:?}"))
}

pub(crate) fn closed() -> Error {
    Error::from_reason("the document is closed")
}

pub(crate) fn unit(value: u32) -> PdfNativeUnit {
    match value {
        1 => PdfNativeUnit::Points,
        2 => PdfNativeUnit::Cm,
        3 => PdfNativeUnit::Inches,
        _ => PdfNativeUnit::Mm,
    }
}

pub(crate) fn style(value: u32) -> PdfNativeStyle {
    match value {
        1 => PdfNativeStyle::F,
        2 => PdfNativeStyle::DF,
        3 => PdfNativeStyle::FD,
        _ => PdfNativeStyle::S,
    }
}

/// jsPDF page format names; `None` for unknown names.
pub(crate) fn paper_size(name: &str) -> Option<PdfNativePaperSize> {
    use PdfNativeStandardPaperSize as S;
    let standard = match name {
        "a0" => S::A0,
        "a1" => S::A1,
        "a2" => S::A2,
        "a3" => S::A3,
        "a4" => S::A4,
        "a5" => S::A5,
        "a6" => S::A6,
        "a7" => S::A7,
        "a8" => S::A8,
        "a9" => S::A9,
        "a10" => S::A10,
        "b0" => S::B0,
        "b1" => S::B1,
        "b2" => S::B2,
        "b3" => S::B3,
        "b4" => S::B4,
        "b5" => S::B5,
        "b6" => S::B6,
        "b7" => S::B7,
        "b8" => S::B8,
        "b9" => S::B9,
        "b10" => S::B10,
        "c0" => S::C0,
        "c1" => S::C1,
        "c2" => S::C2,
        "c3" => S::C3,
        "c4" => S::C4,
        "c5" => S::C5,
        "c6" => S::C6,
        "c7" => S::C7,
        "c8" => S::C8,
        "c9" => S::C9,
        "c10" => S::C10,
        "letter" => S::USLetterAnsiA,
        "government-letter" => S::USGovernmentLetter,
        "legal" => S::USLegal,
        "junior-legal" => S::USJuniorLegal,
        "tabloid" => S::USLedgerTabloidAnsiB,
        "dl" => return Some(PdfNativePaperSize::Custom(110., 220.)),
        "ledger" => return Some(PdfNativePaperSize::Custom(432., 279.)),
        "credit-card" => return Some(PdfNativePaperSize::Custom(85.6, 53.98)),
        _ => return None,
    };
    Some(PdfNativePaperSize::StandardPaper(standard))
}

pub(crate) fn push_rect(out: &mut Vec<f32>, rect: &PdfNativeRect) {
    out.extend_from_slice(&[rect.left, rect.top, rect.right, rect.bottom]);
}

pub(crate) fn rect_array(rect: &PdfNativeRect) -> Vec<f64> {
    vec![rect.left as f64, rect.top as f64, rect.right as f64, rect.bottom as f64]
}

#[napi(object)]
pub struct NSCPdfLink {
    /// [left, top, right, bottom] in view space of the link's page.
    pub rect: Vec<f64>,
    /// `page`, `uri`, `external` or `unsupported`.
    pub kind: String,
    pub page_index: Option<u32>,
    /// Destination in PDF user space of the target page.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub zoom: Option<f64>,
    pub uri: Option<String>,
}

impl From<&PdfNativeLink> for NSCPdfLink {
    fn from(link: &PdfNativeLink) -> Self {
        let mut out = NSCPdfLink {
            rect: rect_array(&link.rect),
            kind: String::new(),
            page_index: None,
            x: None,
            y: None,
            zoom: None,
            uri: None,
        };
        match &link.target {
            PdfNativeLinkTarget::Destination(d) => {
                out.kind = "page".into();
                out.page_index = Some(d.page_index);
                out.x = d.x.map(f64::from);
                out.y = d.y.map(f64::from);
                out.zoom = d.zoom.map(f64::from);
            }
            PdfNativeLinkTarget::Uri(uri) => {
                out.kind = "uri".into();
                out.uri = Some(uri.clone());
            }
            PdfNativeLinkTarget::External(path) => {
                out.kind = "external".into();
                out.uri = path.clone();
            }
            PdfNativeLinkTarget::Unsupported => out.kind = "unsupported".into(),
        }
        out
    }
}

/// A `Float32Array`, or a plain `[]` when empty: NativeScript's JavaScriptCore Node-API crashes
/// creating zero-length typed arrays.
pub(crate) type F32List = Either<Float32Array, Vec<u32>>;
pub(crate) type U32List = Either<Uint32Array, Vec<u32>>;

pub(crate) fn f32_list(values: Vec<f32>) -> F32List {
    if values.is_empty() {
        Either::B(Vec::new())
    } else {
        Either::A(Float32Array::new(values))
    }
}

pub(crate) fn u32_list(values: Vec<u32>) -> U32List {
    if values.is_empty() {
        Either::B(values)
    } else {
        Either::A(Uint32Array::new(values))
    }
}
