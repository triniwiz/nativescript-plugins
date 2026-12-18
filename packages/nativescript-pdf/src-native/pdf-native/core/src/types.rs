//! Viewer coordinates ("view space") are PDF points with a top-left origin, y growing downwards,
//! with the page's crop box and `/Rotate` applied: the space a page is displayed in at scale 1.
//! Destinations keep the document's own PDF user space (bottom-left origin) and can be mapped
//! with `PdfNativeDocument::page_to_view`.

use std::ops::Range;

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PdfNativeRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl PdfNativeRect {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn union(&self, other: &PdfNativeRect) -> PdfNativeRect {
        PdfNativeRect {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PdfNativeSize {
    pub width: f32,
    pub height: f32,
}

/// Quarter turns, clockwise.
#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum PdfNativePageRotation {
    #[default]
    None = 0,
    Cw90 = 1,
    Cw180 = 2,
    Cw270 = 3,
}

impl PdfNativePageRotation {
    pub fn from_quarter_turns(turns: i32) -> Self {
        match turns.rem_euclid(4) {
            1 => Self::Cw90,
            2 => Self::Cw180,
            3 => Self::Cw270,
            _ => Self::None,
        }
    }

    pub fn from_degrees(degrees: i32) -> Self {
        Self::from_quarter_turns(degrees.div_euclid(90))
    }

    pub fn degrees(self) -> i32 {
        self as i32 * 90
    }
}

/// A position inside the document. `x`/`y` are PDF user space of the target page.
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PdfNativeDestination {
    pub page_index: u32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub zoom: Option<f32>,
}

impl PdfNativeDestination {
    pub fn page(page_index: u32) -> Self {
        Self {
            page_index,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PdfNativeLinkTarget {
    Destination(PdfNativeDestination),
    Uri(String),
    /// Launch or remote go-to action; holds the file path when PDFium reports one.
    External(Option<String>),
    Unsupported,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfNativeLink {
    /// View space of the page the link is on.
    pub rect: PdfNativeRect,
    pub target: PdfNativeLinkTarget,
}

/// A URL detected in the page text (not a link annotation).
#[derive(Debug, Clone, PartialEq)]
pub struct PdfNativeWebLink {
    pub url: String,
    pub start: u32,
    pub count: u32,
    pub rects: Vec<PdfNativeRect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfNativeOutlineItem {
    pub title: String,
    pub target: PdfNativeLinkTarget,
    pub children: Vec<PdfNativeOutlineItem>,
    /// Ignored for items read from a document.
    pub open: bool,
}

impl PdfNativeOutlineItem {
    pub fn new(title: impl Into<String>, destination: PdfNativeDestination) -> Self {
        Self {
            title: title.into(),
            target: PdfNativeLinkTarget::Destination(destination),
            children: Vec::new(),
            open: false,
        }
    }

    pub fn with_children(mut self, children: Vec<PdfNativeOutlineItem>) -> Self {
        self.children = children;
        self
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum PdfNativeMetadataKey {
    Title,
    Author,
    Subject,
    Keywords,
    Creator,
    Producer,
    CreationDate,
    ModificationDate,
}

impl PdfNativeMetadataKey {
    pub const ALL: [PdfNativeMetadataKey; 8] = [
        Self::Title,
        Self::Author,
        Self::Subject,
        Self::Keywords,
        Self::Creator,
        Self::Producer,
        Self::CreationDate,
        Self::ModificationDate,
    ];

    /// The Info-dictionary key.
    pub fn pdf_key(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Author => "Author",
            Self::Subject => "Subject",
            Self::Keywords => "Keywords",
            Self::Creator => "Creator",
            Self::Producer => "Producer",
            Self::CreationDate => "CreationDate",
            Self::ModificationDate => "ModDate",
        }
    }
}

/// Dates are raw PDF date strings (`D:YYYYMMDDHHmmSSOHH'mm'`); see [PdfNativeDate].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PdfNativeMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub producer: Option<String>,
    pub creation_date: Option<String>,
    pub modification_date: Option<String>,
}

impl PdfNativeMetadata {
    pub fn get(&self, key: PdfNativeMetadataKey) -> Option<&str> {
        self.slot(key).as_deref()
    }

    pub fn set(&mut self, key: PdfNativeMetadataKey, value: Option<String>) {
        *self.slot_mut(key) = value;
    }

    fn slot(&self, key: PdfNativeMetadataKey) -> &Option<String> {
        match key {
            PdfNativeMetadataKey::Title => &self.title,
            PdfNativeMetadataKey::Author => &self.author,
            PdfNativeMetadataKey::Subject => &self.subject,
            PdfNativeMetadataKey::Keywords => &self.keywords,
            PdfNativeMetadataKey::Creator => &self.creator,
            PdfNativeMetadataKey::Producer => &self.producer,
            PdfNativeMetadataKey::CreationDate => &self.creation_date,
            PdfNativeMetadataKey::ModificationDate => &self.modification_date,
        }
    }

    fn slot_mut(&mut self, key: PdfNativeMetadataKey) -> &mut Option<String> {
        match key {
            PdfNativeMetadataKey::Title => &mut self.title,
            PdfNativeMetadataKey::Author => &mut self.author,
            PdfNativeMetadataKey::Subject => &mut self.subject,
            PdfNativeMetadataKey::Keywords => &mut self.keywords,
            PdfNativeMetadataKey::Creator => &mut self.creator,
            PdfNativeMetadataKey::Producer => &mut self.producer,
            PdfNativeMetadataKey::CreationDate => &mut self.creation_date,
            PdfNativeMetadataKey::ModificationDate => &mut self.modification_date,
        }
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeDate {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub utc_offset_minutes: i16,
}

impl PdfNativeDate {
    pub fn parse(value: &str) -> Option<Self> {
        let value = value.trim();
        let value = value.strip_prefix("D:").unwrap_or(value).as_bytes();
        if value.len() < 4 {
            return None;
        }
        let num = |range: Range<usize>, default: u16| -> Option<u16> {
            match value.get(range) {
                Some(digits) if digits.iter().all(u8::is_ascii_digit) => Some(
                    digits
                        .iter()
                        .fold(0u16, |acc, d| acc * 10 + (d - b'0') as u16),
                ),
                Some(_) => None,
                None => Some(default),
            }
        };
        let year = num(0..4, 0)?;
        let month = num(4..6, 1)? as u8;
        let day = num(6..8, 1)? as u8;
        let hour = num(8..10, 0)? as u8;
        let minute = num(10..12, 0)? as u8;
        let second = num(12..14, 0)? as u8;
        if !(1..=12).contains(&month)
            || !(1..=31).contains(&day)
            || hour > 23
            || minute > 59
            || second > 59
        {
            return None;
        }
        let utc_offset_minutes = match value.get(14) {
            Some(sign @ (b'+' | b'-')) => {
                let digits: [u8; 4] = {
                    let mut out = [b'0'; 4];
                    let mut n = 0;
                    for &c in &value[15..] {
                        if c.is_ascii_digit() && n < 4 {
                            out[n] = c;
                            n += 1;
                        }
                    }
                    out
                };
                let hours = ((digits[0] - b'0') * 10 + (digits[1] - b'0')) as i16;
                let minutes = ((digits[2] - b'0') * 10 + (digits[3] - b'0')) as i16;
                let offset = hours * 60 + minutes;
                if *sign == b'-' { -offset } else { offset }
            }
            _ => 0,
        };
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            utc_offset_minutes,
        })
    }

    pub fn to_pdf_string(&self) -> String {
        let offset = self.utc_offset_minutes;
        let tz = if offset == 0 {
            "Z".to_string()
        } else {
            let sign = if offset < 0 { '-' } else { '+' };
            let offset = offset.unsigned_abs();
            format!("{sign}{:02}'{:02}'", offset / 60, offset % 60)
        };
        format!(
            "D:{:04}{:02}{:02}{:02}{:02}{:02}{tz}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeSearchOptions {
    pub match_case: bool,
    pub whole_word: bool,
    /// Report overlapping matches ("aa" in "aaa" matches twice).
    pub consecutive: bool,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeTextMatch {
    pub start: u32,
    pub count: u32,
    /// Range into [PdfNativePageMatches::rects].
    pub rects_start: u32,
    pub rects_len: u32,
}

/// Matches found on one page. Reuse one instance across pages to avoid reallocating.
#[derive(Debug, Clone, Default)]
pub struct PdfNativePageMatches {
    pub page_index: u32,
    pub matches: Vec<PdfNativeTextMatch>,
    /// View-space rects for every match, concatenated.
    pub rects: Vec<PdfNativeRect>,
}

impl PdfNativePageMatches {
    pub fn clear(&mut self) {
        self.matches.clear();
        self.rects.clear();
    }

    pub fn len(&self) -> usize {
        self.matches.len()
    }

    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
    }

    pub fn rects_for(&self, m: &PdfNativeTextMatch) -> &[PdfNativeRect] {
        let start = m.rects_start as usize;
        &self.rects[start..start + m.rects_len as usize]
    }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeSearchSummary {
    pub pages_searched: u32,
    pub total_matches: u32,
    pub cancelled: bool,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeTextSpan {
    pub start: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct PdfNativeWordBox {
    pub start: u32,
    pub count: u32,
    pub rect: PdfNativeRect,
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum PdfNativePixelFormat {
    #[default]
    Rgba,
    /// B, G, R, A bytes (CoreGraphics little-endian premultiplied-first, Windows DIB).
    Bgra,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct PdfNativeRenderOptions {
    pub format: PdfNativePixelFormat,
    /// Annotation appearance streams other than form widgets.
    pub annotations: bool,
    /// Form field widgets, drawn through the document's form environment.
    pub forms: bool,
    pub lcd_text: bool,
    pub grayscale: bool,
    /// Lets PDFium drop decoded images after rendering; lowers memory on image-heavy documents.
    pub limited_image_cache: bool,
    pub printing: bool,
    pub no_smooth_text: bool,
    pub no_smooth_image: bool,
    pub no_smooth_path: bool,
    /// 0xAARRGGBB fill before rendering, `None` leaves the buffer as is.
    pub background: Option<u32>,
}

impl Default for PdfNativeRenderOptions {
    fn default() -> Self {
        Self {
            format: PdfNativePixelFormat::Rgba,
            annotations: true,
            forms: false,
            lcd_text: false,
            grayscale: false,
            limited_image_cache: false,
            printing: false,
            no_smooth_text: false,
            no_smooth_image: false,
            no_smooth_path: false,
            background: Some(0xFFFF_FFFF),
        }
    }
}

/// `FPDF_GetDocPermissions` / encryption `/P` bits.
pub mod permissions {
    pub const PRINT: u32 = 1 << 2;
    pub const MODIFY: u32 = 1 << 3;
    pub const COPY: u32 = 1 << 4;
    pub const ANNOTATE: u32 = 1 << 5;
    pub const FILL_FORMS: u32 = 1 << 8;
    pub const ACCESSIBILITY: u32 = 1 << 9;
    pub const ASSEMBLE: u32 = 1 << 10;
    pub const PRINT_HIGH_QUALITY: u32 = 1 << 11;
    pub const ALL: u32 = PRINT
        | MODIFY
        | COPY
        | ANNOTATE
        | FILL_FORMS
        | ACCESSIBILITY
        | ASSEMBLE
        | PRINT_HIGH_QUALITY;
}

#[repr(C)]
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum PdfNativeEncryptionAlgorithm {
    /// RC4 128-bit (V2/R3); legacy, for old readers only.
    Rc4_128,
    /// AES-128 (V4/R4).
    Aes128,
    /// AES-256 (V5/R6, PDF 2.0).
    #[default]
    Aes256,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfNativeEncryption {
    pub user_password: String,
    /// Falls back to the user password when empty.
    pub owner_password: String,
    /// See [permissions].
    pub permissions: u32,
    pub algorithm: PdfNativeEncryptionAlgorithm,
    pub encrypt_metadata: bool,
}

impl Default for PdfNativeEncryption {
    fn default() -> Self {
        Self {
            user_password: String::new(),
            owner_password: String::new(),
            permissions: permissions::ALL,
            algorithm: PdfNativeEncryptionAlgorithm::Aes256,
            encrypt_metadata: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PdfNativeSaveOptions {
    /// Append changes to the original bytes (keeps signatures valid). Only applies to documents
    /// loaded from an existing source and is ignored when `encryption` is set.
    pub incremental: bool,
    /// PDF version times ten, e.g. 17 for 1.7.
    pub version: Option<i32>,
    /// Drop the source document's encryption.
    pub remove_security: bool,
    pub encryption: Option<PdfNativeEncryption>,
}
