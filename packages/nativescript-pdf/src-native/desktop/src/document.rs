use napi::bindgen_prelude::*;
use pdf_core::document::{
    PdfNativeDocument, PdfNativeDocumentConfig, PdfNativeOrientation, PdfNativePaperSize, PdfNativeRotationDirection, PdfNativeStandardPaperSize,
    PdfNativeRotationOrMatrix, PdfNativeTextAlignment, PdfNativeTextBaseline, PdfNativeTextOptions,
};
use pdf_core::types::*;
use pdf_core::viewer::PdfNativeSearchQuery;
use ::image::ImageEncoder;
use serde::{Deserialize, Serialize};

use crate::image::NSCPdfImage;
use crate::shared::{DocCell, SharedDoc};
use crate::util::{f32_list, paper_size, pdf_error, push_rect, rect_array, u32_list, unit, F32List, NSCPdfLink, U32List};

/// Layout of the packed `text()` options.
pub(crate) const TEXT_OPTION_COUNT: usize = 15;

#[napi(js_name = "NSCPdfDocument")]
pub struct NSCPdfDocument {
    pub(crate) inner: SharedDoc,
    units: u32,
}

impl NSCPdfDocument {
    pub(crate) fn wrap(doc: PdfNativeDocument<'static>, units: u32) -> Self {
        Self { inner: DocCell::new(doc), units }
    }

    pub(crate) fn from_shared(inner: SharedDoc) -> Self {
        Self { inner, units: 0 }
    }

    fn read<R>(&self, f: impl FnOnce(&PdfNativeDocument<'static>) -> R) -> Result<R> {
        self.inner.read(f)
    }

    fn write<R>(&self, f: impl FnOnce(&mut PdfNativeDocument<'static>) -> R) -> Result<R> {
        self.inner.write(f)
    }
}

fn open_path(path: &str, password: Option<&str>) -> Result<PdfNativeDocument<'static>> {
    let pdf = crate::pdf()?;
    let _guard = pdf_core::pdfium_guard();
    pdf.load_from_path(path, password).map_err(pdf_error)
}

fn open_bytes(data: Vec<u8>, password: Option<&str>) -> Result<PdfNativeDocument<'static>> {
    let pdf = crate::pdf()?;
    let _guard = pdf_core::pdfium_guard();
    pdf.load_from_vec(data, password).map_err(pdf_error)
}

pub struct OpenTask {
    path: Option<String>,
    data: Option<Uint8Array>,
    password: Option<String>,
}

impl Task for OpenTask {
    type Output = SharedDoc;
    type JsValue = NSCPdfDocument;

    fn compute(&mut self) -> Result<SharedDoc> {
        let password = self.password.as_deref();
        let doc = match (&self.path, self.data.take()) {
            (Some(path), _) => open_path(path, password)?,
            (None, Some(data)) => open_bytes(data.to_vec(), password)?,
            _ => return Err(Error::from_reason("nothing to open")),
        };
        Ok(DocCell::opened(doc, self.path.clone(), self.password.clone()))
    }

    fn resolve(&mut self, _env: Env, output: SharedDoc) -> Result<NSCPdfDocument> {
        Ok(NSCPdfDocument::from_shared(output))
    }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct MetadataJson {
    title: Option<String>,
    author: Option<String>,
    subject: Option<String>,
    keywords: Option<String>,
    creator: Option<String>,
    producer: Option<String>,
    creation_date: Option<String>,
    modification_date: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OutlineJson {
    title: String,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default, alias = "page")]
    page_index: Option<u32>,
    #[serde(default)]
    x: Option<f32>,
    #[serde(default)]
    y: Option<f32>,
    #[serde(default)]
    zoom: Option<f32>,
    #[serde(default)]
    uri: Option<String>,
    #[serde(default)]
    open: bool,
    #[serde(default)]
    children: Vec<OutlineJson>,
}

impl From<&PdfNativeOutlineItem> for OutlineJson {
    fn from(item: &PdfNativeOutlineItem) -> Self {
        let mut out = OutlineJson {
            title: item.title.clone(),
            kind: None,
            page_index: None,
            x: None,
            y: None,
            zoom: None,
            uri: None,
            open: item.open,
            children: item.children.iter().map(OutlineJson::from).collect(),
        };
        match &item.target {
            PdfNativeLinkTarget::Destination(d) => {
                out.kind = Some("page".into());
                out.page_index = Some(d.page_index);
                out.x = d.x;
                out.y = d.y;
                out.zoom = d.zoom;
            }
            PdfNativeLinkTarget::Uri(uri) => {
                out.kind = Some("uri".into());
                out.uri = Some(uri.clone());
            }
            PdfNativeLinkTarget::External(path) => {
                out.kind = Some("external".into());
                out.uri = path.clone();
            }
            PdfNativeLinkTarget::Unsupported => out.kind = Some("unsupported".into()),
        }
        out
    }
}

impl From<OutlineJson> for PdfNativeOutlineItem {
    fn from(item: OutlineJson) -> Self {
        let target = match (item.kind.as_deref(), item.uri) {
            (Some("uri"), Some(uri)) => PdfNativeLinkTarget::Uri(uri),
            _ => PdfNativeLinkTarget::Destination(PdfNativeDestination {
                page_index: item.page_index.unwrap_or(0),
                x: item.x,
                y: item.y,
                zoom: item.zoom,
            }),
        };
        PdfNativeOutlineItem {
            title: item.title,
            target,
            children: item.children.into_iter().map(PdfNativeOutlineItem::from).collect(),
            open: item.open,
        }
    }
}

#[napi(object)]
pub struct NSCPdfSaveOptions {
    pub incremental: Option<bool>,
    /// PDF version times ten, e.g. 17 for 1.7.
    pub version: Option<i32>,
    pub remove_security: Option<bool>,
    pub user_password: Option<String>,
    pub owner_password: Option<String>,
    pub permissions: Option<u32>,
    /// `rc4`, `aes128` or `aes256` (default).
    pub algorithm: Option<String>,
    pub encrypt_metadata: Option<bool>,
}

fn save_options(options: Option<NSCPdfSaveOptions>) -> PdfNativeSaveOptions {
    let Some(o) = options else { return PdfNativeSaveOptions::default() };
    let encryption = if o.user_password.is_some() || o.owner_password.is_some() || o.permissions.is_some() {
        let mut e = PdfNativeEncryption {
            user_password: o.user_password.unwrap_or_default(),
            owner_password: o.owner_password.unwrap_or_default(),
            ..Default::default()
        };
        if let Some(p) = o.permissions {
            e.permissions = p;
        }
        e.algorithm = match o.algorithm.as_deref() {
            Some("rc4") => PdfNativeEncryptionAlgorithm::Rc4_128,
            Some("aes128") => PdfNativeEncryptionAlgorithm::Aes128,
            _ => PdfNativeEncryptionAlgorithm::Aes256,
        };
        if let Some(m) = o.encrypt_metadata {
            e.encrypt_metadata = m;
        }
        Some(e)
    } else {
        None
    };
    PdfNativeSaveOptions {
        incremental: o.incremental.unwrap_or(false),
        version: o.version,
        remove_security: o.remove_security.unwrap_or(false),
        encryption,
    }
}

pub struct SaveTask {
    doc: SharedDoc,
    path: Option<String>,
    options: PdfNativeSaveOptions,
}

impl Task for SaveTask {
    type Output = Option<Vec<u8>>;
    type JsValue = Either<Buffer, ()>;

    fn compute(&mut self) -> Result<Option<Vec<u8>>> {
        match &self.path {
            Some(path) => {
                self.doc.read(|d| d.save_to_path(path, &self.options))?.map_err(pdf_error)?;
                Ok(None)
            }
            None => Ok(Some(self.doc.read(|d| d.save(&self.options))?.map_err(pdf_error)?)),
        }
    }

    fn resolve(&mut self, _env: Env, output: Option<Vec<u8>>) -> Result<Either<Buffer, ()>> {
        Ok(match output {
            Some(bytes) => Either::A(bytes.into()),
            None => Either::B(()),
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct TileArgs {
    pub index: u32,
    pub scale: f32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub options: PdfNativeRenderOptions,
}

pub(crate) fn render_options(format: Option<u32>, background: Option<u32>, flags: Option<u32>) -> PdfNativeRenderOptions {
    let flags = flags.unwrap_or(1);
    PdfNativeRenderOptions {
        format: if format == Some(1) { PdfNativePixelFormat::Bgra } else { PdfNativePixelFormat::Rgba },
        annotations: flags & 1 != 0,
        lcd_text: flags & 2 != 0,
        grayscale: flags & 4 != 0,
        limited_image_cache: flags & 8 != 0,
        printing: flags & 16 != 0,
        forms: flags & 32 != 0,
        background: Some(background.unwrap_or(0xFFFF_FFFF)),
        ..Default::default()
    }
}

pub struct PageArgs {
    index: u32,
    scale: Option<f64>,
    width: Option<u32>,
    height: Option<u32>,
    annotations: bool,
    forms: bool,
    background: u32,
}

fn render_png(doc: &DocCell, a: &PageArgs) -> Result<Vec<u8>> {
    let size = doc.read(|d| d.page_size(a.index))?.ok_or_else(|| Error::from_reason(format!("no page {}", a.index)))?;
    let (pw, ph) = (size.width.max(1.) as f64, size.height.max(1.) as f64);
    let scale = match (a.width, a.height) {
        (Some(w), Some(h)) => (w as f64 / pw).min(h as f64 / ph),
        (Some(w), None) => w as f64 / pw,
        (None, Some(h)) => h as f64 / ph,
        (None, None) => a.scale.unwrap_or(1.),
    };
    let scale = scale.clamp(0.01, 64.) as f32;
    let (w, h) = doc
        .read(|d| d.rendered_page_size(a.index, scale))?
        .ok_or_else(|| Error::from_reason(format!("no page {}", a.index)))?;
    let mut pixels = vec![0u8; w as usize * h as usize * 4];
    let options = render_options(Some(0), Some(a.background), Some(a.annotations as u32 | (a.forms as u32) << 5));
    doc.read(|d| d.render_tile(a.index, scale, 0, 0, w, h, w as usize * 4, &options, &mut pixels))?.map_err(pdf_error)?;
    let mut png = Vec::new();
    ::image::codecs::png::PngEncoder::new_with_quality(&mut png, ::image::codecs::png::CompressionType::Fast, ::image::codecs::png::FilterType::Sub)
        .write_image(&pixels, w, h, ::image::ExtendedColorType::Rgba8)
        .map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(png)
}

pub struct PageTask {
    doc: SharedDoc,
    args: PageArgs,
}

impl Task for PageTask {
    type Output = Vec<u8>;
    type JsValue = Buffer;

    fn compute(&mut self) -> Result<Vec<u8>> {
        render_png(&self.doc, &self.args)
    }

    fn resolve(&mut self, _env: Env, output: Vec<u8>) -> Result<Buffer> {
        Ok(output.into())
    }
}

pub struct RenderTask {
    doc: SharedDoc,
    args: TileArgs,
    buffer: Uint8Array,
}

impl Task for RenderTask {
    type Output = ();
    type JsValue = ();

    fn compute(&mut self) -> Result<()> {
        let a = self.args;
        let buffer = unsafe { self.buffer.as_mut() };
        self.doc
            .read(|d| d.render_tile(a.index, a.scale, a.x, a.y, a.width, a.height, a.stride, &a.options, buffer))?
            .map_err(pdf_error)
    }

    fn resolve(&mut self, _env: Env, _output: ()) -> Result<()> {
        Ok(())
    }
}

#[napi(object, object_from_js = false)]
pub struct NSCPdfPageMatches {
    pub page_index: u32,
    /// [start, count, rectsStart, rectsLength] per match.
    pub matches: U32List,
    /// [left, top, right, bottom] per rect, view space.
    pub rects: F32List,
}

pub(crate) fn page_matches(m: &PdfNativePageMatches) -> NSCPdfPageMatches {
    let mut matches = Vec::with_capacity(m.matches.len() * 4);
    for x in &m.matches {
        matches.extend_from_slice(&[x.start, x.count, x.rects_start, x.rects_len]);
    }
    let mut rects = Vec::with_capacity(m.rects.len() * 4);
    for r in &m.rects {
        push_rect(&mut rects, r);
    }
    NSCPdfPageMatches { page_index: m.page_index, matches: u32_list(matches), rects: f32_list(rects) }
}

pub(crate) fn search_options(flags: Option<u32>) -> PdfNativeSearchOptions {
    let flags = flags.unwrap_or(0);
    PdfNativeSearchOptions { match_case: flags & 1 != 0, whole_word: flags & 2 != 0, consecutive: flags & 4 != 0 }
}

#[napi(object, object_from_js = false)]
pub struct NSCPdfWebLink {
    pub url: String,
    pub start: u32,
    pub count: u32,
    pub rects: F32List,
}

#[napi]
impl NSCPdfDocument {
    /// A new single-page document for drawing. `units`: 0 mm (default), 1 points, 2 cm, 3 inches.
    #[napi(constructor)]
    pub fn new(units: Option<u32>, size: Option<String>, landscape: Option<bool>) -> Result<Self> {
        let pdf = crate::pdf()?;
        let units = units.unwrap_or(0);
        let mut config = PdfNativeDocumentConfig::default();
        config.set_units(unit(units));
        if let Some(size) = size.as_deref().and_then(paper_size) {
            config.set_size(size);
        }
        if landscape == Some(true) {
            config.set_orientation(PdfNativeOrientation::Landscape);
        }
        let _guard = pdf_core::pdfium_guard();
        let doc = PdfNativeDocument::new(pdf, config).map_err(pdf_error)?;
        Ok(Self::wrap(doc, units))
    }

    /// Streams the file from disk; pages are read on demand.
    #[napi(factory)]
    pub fn open(path: String, password: Option<String>) -> Result<Self> {
        let doc = open_path(&path, password.as_deref())?;
        Ok(Self::from_shared(DocCell::opened(doc, Some(path), password)))
    }

    #[napi(ts_return_type = "Promise<NSCPdfDocument>")]
    pub fn open_async(path: String, password: Option<String>) -> AsyncTask<OpenTask> {
        AsyncTask::new(OpenTask { path: Some(path), data: None, password })
    }

    #[napi(factory)]
    pub fn from_bytes(data: &[u8], password: Option<String>) -> Result<Self> {
        let doc = open_bytes(data.to_vec(), password.as_deref())?;
        Ok(Self::from_shared(DocCell::opened(doc, None, password)))
    }

    #[napi(ts_return_type = "Promise<NSCPdfDocument>")]
    pub fn from_bytes_async(data: Uint8Array, password: Option<String>) -> AsyncTask<OpenTask> {
        AsyncTask::new(OpenTask { path: None, data: Some(data), password })
    }

    /// A document with no pages, e.g. as a merge target.
    #[napi(factory)]
    pub fn create_empty() -> Result<Self> {
        let pdf = crate::pdf()?;
        let _guard = pdf_core::pdfium_guard();
        Ok(Self::wrap(pdf.create_empty_document().map_err(pdf_error)?, 0))
    }

    #[napi]
    pub fn close(&self) {
        self.inner.close();
    }

    #[napi(getter)]
    pub fn closed(&self) -> bool {
        self.inner.is_closed()
    }

    /// Bumped by every edit; viewers compare it to refresh.
    #[napi(getter)]
    pub fn revision(&self) -> f64 {
        self.inner.revision() as f64
    }

    #[napi(getter)]
    pub fn units(&self) -> u32 {
        self.units
    }

    /// Units for drawing ops on an opened document.
    #[napi(setter)]
    pub fn set_units(&mut self, value: u32) -> Result<()> {
        self.units = value;
        self.inner.configure(|d| d.set_units(unit(value)))
    }

    /// View-space [left, top, right, bottom] of the object drawn last on the current page.
    #[napi]
    pub fn last_object_bounds(&self) -> Result<Option<Vec<f64>>> {
        let rect = self.read(|d| d.last_object_bounds())?.map_err(pdf_error)?;
        Ok(rect.map(|r| vec![r.left as f64, r.top as f64, r.right as f64, r.bottom as f64]))
    }

    /// View-space [x, y, width, height] per line drawn by the last text call.
    #[napi]
    pub fn last_text_bounds(&self) -> Result<Vec<f64>> {
        let mut rects = Vec::new();
        self.read(|d| d.last_text_bounds(&mut rects))?.map_err(pdf_error)?;
        let mut out = Vec::with_capacity(rects.len() * 4);
        for r in &rects {
            out.extend_from_slice(&[r.left as f64, r.top as f64, r.width() as f64, r.height() as f64]);
        }
        Ok(out)
    }

    /// [width, height] in points.
    #[napi]
    pub fn page_size(&self, index: u32) -> Result<Option<Vec<f64>>> {
        Ok(self.read(|d| d.page_size(index))?.map(|s| vec![s.width as f64, s.height as f64]))
    }

    /// Inserts a blank page at `index`; `size` is a jsPDF format name, `width`/`height` a custom
    /// size in document units (default A4).
    #[napi]
    pub fn insert_page(&self, index: u32, size: Option<String>, width: Option<f64>, height: Option<f64>, landscape: Option<bool>) -> Result<()> {
        let paper = match (width, height) {
            (Some(w), Some(h)) => PdfNativePaperSize::Custom(w as f32, h as f32),
            _ => size.as_deref().and_then(paper_size).unwrap_or(PdfNativePaperSize::StandardPaper(PdfNativeStandardPaperSize::A4)),
        };
        let orientation = if landscape == Some(true) { PdfNativeOrientation::Landscape } else { PdfNativeOrientation::Portrait };
        let resolved = paper.to_pdfium(orientation, unit(self.units), 1.);
        let (w, h) = (resolved.width().value, resolved.height().value);
        self.write(|d| d.insert_blank_page(index, w, h))?.map_err(pdf_error)
    }

    /// The whole page as PNG. `scale` is pixels per point unless `width`/`height` bound it.
    /// `background`: 0xAARRGGBB, 0 for transparent. `forms` draws form field widgets.
    #[napi]
    pub fn render_page(&self, index: u32, scale: Option<f64>, width: Option<u32>, height: Option<u32>, annotations: Option<bool>, background: Option<u32>, forms: Option<bool>) -> Result<Buffer> {
        let args = PageArgs { index, scale, width, height, annotations: annotations.unwrap_or(true), forms: forms.unwrap_or(true), background: background.unwrap_or(0xFFFF_FFFF) };
        Ok(render_png(&self.inner, &args)?.into())
    }

    #[napi(ts_return_type = "Promise<Buffer>")]
    pub fn render_page_async(&self, index: u32, scale: Option<f64>, width: Option<u32>, height: Option<u32>, annotations: Option<bool>, background: Option<u32>, forms: Option<bool>) -> AsyncTask<PageTask> {
        let args = PageArgs { index, scale, width, height, annotations: annotations.unwrap_or(true), forms: forms.unwrap_or(true), background: background.unwrap_or(0xFFFF_FFFF) };
        AsyncTask::new(PageTask { doc: self.inner.clone(), args })
    }

    #[napi]
    pub fn add_font(&self, path: String, id: String, style: String, weight: String, encoding: String) -> Result<bool> {
        let (ttf, cid) = font_kind(&encoding);
        self.write(|d| d.add_font(&path, &id, &style, &weight, ttf, cid))
    }

    #[napi]
    pub fn add_font_bytes(&self, data: &[u8], id: String, style: String, weight: String, encoding: String) -> Result<bool> {
        let (ttf, cid) = font_kind(&encoding);
        self.write(|d| d.add_font_with_bytes(data, &id, &style, &weight, ttf, cid))
    }

    #[napi]
    pub fn set_font(&self, name: String, style: String, weight: Option<String>) -> Result<()> {
        let weight = weight.unwrap_or_else(|| match style.as_str() {
            "bolditalic" | "bold" => "bold".into(),
            "italic" | "normal" => style.clone(),
            _ => "normal".into(),
        });
        self.write(|d| d.set_font(&name, &style, &weight))
    }

    /// `options` is the packed layout written by the JS layer (see `TEXT_OPTION_COUNT`).
    #[napi]
    pub fn text(&self, text: String, x: f64, y: f64, options: Option<&[f64]>) -> Result<()> {
        let options = match options {
            Some(o) if o.len() >= TEXT_OPTION_COUNT => text_options(o),
            _ => PdfNativeTextOptions::default(),
        };
        self.write(|d| d.add_text(&text, x as f32, y as f32, options))?.map_err(pdf_error)
    }

    /// `style`: 0 stroke, 1 fill, 2 fill-then-stroke (DF), 3 FD.
    #[napi]
    pub fn rect(&self, x: f64, y: f64, width: f64, height: f64, style: Option<u32>) -> Result<()> {
        let s = crate::util::style(style.unwrap_or(0));
        self.write(|d| d.rect(x as f32, y as f32, width as f32, height as f32, s))?.map_err(pdf_error)
    }

    #[napi]
    pub fn rounded_rect(&self, x: f64, y: f64, width: f64, height: f64, rx: f64, ry: f64, style: Option<u32>) -> Result<()> {
        let s = crate::util::style(style.unwrap_or(0));
        self.write(|d| d.rounded_rect(x as f32, y as f32, width as f32, height as f32, rx as f32, ry as f32, s))?
            .map_err(pdf_error)
    }

    #[napi]
    pub fn circle(&self, x: f64, y: f64, r: f64, style: Option<u32>) -> Result<()> {
        let s = crate::util::style(style.unwrap_or(0));
        self.write(|d| d.circle(x as f32, y as f32, r as f32, s))?.map_err(pdf_error)
    }

    #[napi]
    pub fn ellipse(&self, x: f64, y: f64, rx: f64, ry: f64, style: Option<u32>) -> Result<()> {
        let s = crate::util::style(style.unwrap_or(0));
        self.write(|d| d.ellipse(x as f32, y as f32, rx as f32, ry as f32, s))?.map_err(pdf_error)
    }

    /// Encoded image bytes (PNG, JPEG).
    #[napi]
    pub fn add_image(&self, data: &[u8], x: f64, y: f64, width: Option<f64>, height: Option<f64>) -> Result<()> {
        self.write(|d| d.add_image(data, x as f32, y as f32, opt(width), opt(height)))?.map_err(pdf_error)
    }

    /// Tightly packed RGBA pixels.
    #[napi]
    pub fn add_image_raw(
        &self,
        data: &[u8],
        image_width: u32,
        image_height: u32,
        x: f64,
        y: f64,
        width: Option<f64>,
        height: Option<f64>,
    ) -> Result<()> {
        if data.len() < image_width as usize * image_height as usize * 4 {
            return Err(Error::from_reason("pixel buffer is smaller than width * height * 4"));
        }
        self.write(|d| d.add_image_raw(data, image_width, image_height, x as f32, y as f32, opt(width), opt(height)))?
            .map_err(pdf_error)
    }

    #[napi]
    pub fn add_pdf_image(&self, image: &NSCPdfImage, x: f64, y: f64, width: Option<f64>, height: Option<f64>) -> Result<()> {
        let mut image = image.inner.lock();
        self.write(|d| d.add_pdf_image(&mut image, x as f32, y as f32, opt(width), opt(height)))?.map_err(pdf_error)
    }

    #[napi]
    pub fn set_font_color(&self, r: u32, g: u32, b: u32, a: Option<u32>) -> Result<()> {
        let (r, g, b, a) = color(r, g, b, a);
        self.write(|d| d.set_font_color(r, g, b, a))
    }

    #[napi]
    pub fn set_fill_color(&self, r: u32, g: u32, b: u32, a: Option<u32>) -> Result<()> {
        let (r, g, b, a) = color(r, g, b, a);
        self.write(|d| d.set_fill_color(r, g, b, a))
    }

    #[napi]
    pub fn set_draw_color(&self, r: u32, g: u32, b: u32, a: Option<u32>) -> Result<()> {
        let (r, g, b, a) = color(r, g, b, a);
        self.write(|d| d.set_draw_color(r, g, b, a))
    }

    #[napi(getter)]
    pub fn get_line_width(&self) -> Result<f64> {
        self.read(|d| d.line_width() as f64)
    }

    #[napi(setter)]
    pub fn set_line_width(&self, value: f64) -> Result<()> {
        self.write(|d| d.set_line_width(value as f32))
    }

    #[napi(getter)]
    pub fn get_font_size(&self) -> Result<f64> {
        self.read(|d| d.font_size() as f64)
    }

    #[napi(setter)]
    pub fn set_font_size(&self, value: f64) -> Result<()> {
        self.write(|d| d.set_font_size(value as f32))
    }

    /// `size` is a jsPDF format name; `width`/`height` (document units) make a custom size.
    #[napi]
    pub fn add_page(&self, size: Option<String>, width: Option<f64>, height: Option<f64>, landscape: Option<bool>) -> Result<()> {
        let size = match (width, height) {
            (Some(w), Some(h)) => Some(PdfNativePaperSize::Custom(w as f32, h as f32)),
            _ => size.as_deref().and_then(paper_size),
        };
        let orientation = landscape.map(|l| if l { PdfNativeOrientation::Landscape } else { PdfNativeOrientation::Portrait });
        self.write(|d| d.add_page(size, orientation))?.map_err(pdf_error)
    }

    #[napi]
    pub fn set_page(&self, index: u32) -> Result<()> {
        self.write(|d| d.set_page(index))
    }

    #[napi(getter)]
    pub fn current_page(&self) -> Result<u32> {
        self.read(|d| d.current_page())
    }

    /// Width of the current drawing page, in document units.
    #[napi(getter)]
    pub fn width(&self) -> Result<f64> {
        self.read(|d| d.current_page_width() as f64)
    }

    #[napi(getter)]
    pub fn height(&self) -> Result<f64> {
        self.read(|d| d.current_page_height() as f64)
    }

    /// Draws a table described by the JS layer's JSON; returns the final [x, y].
    #[napi]
    pub fn table(
        &self,
        env: Env,
        options: String,
        will_draw_page: Option<Unknown<'_>>,
        did_draw_page: Option<Unknown<'_>>,
        will_draw_cell: Option<Unknown<'_>>,
        did_draw_cell: Option<Unknown<'_>>,
    ) -> Result<Vec<f64>> {
        let units = self.units;
        let table = crate::table::build(
            &env,
            &options,
            unit(units),
            [will_draw_page, did_draw_page, will_draw_cell, did_draw_cell],
        )?;
        let (x, y) = self.write(|d| d.table(&table))?.map_err(pdf_error)?;
        Ok(vec![crate::table::to_units(x, unit(units)), crate::table::to_units(y, unit(units))])
    }

    #[napi(getter)]
    pub fn page_count(&self) -> Result<u32> {
        self.read(|d| d.page_count())
    }

    /// View-space [width, height] of every page, interleaved.
    #[napi]
    pub fn page_sizes(&self) -> Result<F32List> {
        let mut sizes = Vec::new();
        self.read(|d| d.page_sizes(&mut sizes))?;
        let mut out = Vec::with_capacity(sizes.len() * 2);
        for s in &sizes {
            out.push(s.width);
            out.push(s.height);
        }
        Ok(f32_list(out))
    }

    #[napi]
    pub fn page_label(&self, index: u32) -> Result<Option<String>> {
        self.read(|d| d.page_label(index))
    }

    /// Degrees, clockwise.
    #[napi]
    pub fn page_rotation(&self, index: u32) -> Result<i32> {
        Ok(self.read(|d| d.page_rotation(index))?.map_err(pdf_error)?.degrees())
    }

    #[napi]
    pub fn page_to_view(&self, index: u32, x: f64, y: f64) -> Result<Vec<f64>> {
        let (x, y) = self.read(|d| d.page_to_view(index, x as f32, y as f32))?.map_err(pdf_error)?;
        Ok(vec![x as f64, y as f64])
    }

    #[napi]
    pub fn view_to_page(&self, index: u32, x: f64, y: f64) -> Result<Vec<f64>> {
        let (x, y) = self.read(|d| d.view_to_page(index, x as f32, y as f32))?.map_err(pdf_error)?;
        Ok(vec![x as f64, y as f64])
    }

    #[napi]
    pub fn set_page_cache_capacity(&self, capacity: u32) -> Result<()> {
        self.read(|d| d.set_page_cache_capacity(capacity as usize))
    }

    #[napi]
    pub fn char_count(&self, index: u32) -> Result<u32> {
        self.read(|d| d.char_count(index))?.map_err(pdf_error)
    }

    #[napi]
    pub fn page_text(&self, index: u32) -> Result<String> {
        self.read(|d| d.page_text(index))?.map_err(pdf_error)
    }

    #[napi]
    pub fn text_range(&self, index: u32, start: u32, count: u32) -> Result<String> {
        self.read(|d| d.text_range(index, start, count))?.map_err(pdf_error)
    }

    #[napi]
    pub fn text_in_rect(&self, index: u32, left: f64, top: f64, right: f64, bottom: f64) -> Result<String> {
        let rect = PdfNativeRect::new(left as f32, top as f32, right as f32, bottom as f32);
        self.read(|d| d.text_in_rect(index, &rect))?.map_err(pdf_error)
    }

    /// -1 when no character is within `tolerance` points.
    #[napi]
    pub fn char_index_at_point(&self, index: u32, x: f64, y: f64, tolerance: Option<f64>) -> Result<i32> {
        let tolerance = tolerance.unwrap_or(4.) as f32;
        let found = self.read(|d| d.char_index_at_point(index, x as f32, y as f32, tolerance))?.map_err(pdf_error)?;
        Ok(found.map_or(-1, |c| c as i32))
    }

    #[napi]
    pub fn char_box(&self, index: u32, char_index: u32) -> Result<Option<Vec<f64>>> {
        Ok(self.read(|d| d.char_box(index, char_index))?.map_err(pdf_error)?.as_ref().map(rect_array))
    }

    #[napi]
    pub fn char_boxes(&self, index: u32) -> Result<F32List> {
        let mut rects = Vec::new();
        self.read(|d| d.char_boxes(index, &mut rects))?.map_err(pdf_error)?;
        Ok(f32_list(flatten(&rects)))
    }

    #[napi]
    pub fn text_rects(&self, index: u32, start: u32, count: u32) -> Result<F32List> {
        let mut rects = Vec::new();
        self.read(|d| d.text_rects(index, start, count, &mut rects))?.map_err(pdf_error)?;
        Ok(f32_list(flatten(&rects)))
    }

    /// [start, count] of the word containing `charIndex`.
    #[napi]
    pub fn word_at(&self, index: u32, char_index: u32) -> Result<Option<Vec<u32>>> {
        Ok(self.read(|d| d.word_at(index, char_index))?.map_err(pdf_error)?.map(|s| vec![s.start, s.count]))
    }

    /// [start, count, left, top, right, bottom] per word.
    #[napi]
    pub fn word_boxes(&self, index: u32) -> Result<F32List> {
        let mut words = Vec::new();
        self.read(|d| d.word_boxes(index, &mut words))?.map_err(pdf_error)?;
        let mut out = Vec::with_capacity(words.len() * 6);
        for w in &words {
            out.extend_from_slice(&[w.start as f32, w.count as f32]);
            push_rect(&mut out, &w.rect);
        }
        Ok(f32_list(out))
    }

    /// `flags`: 1 match case, 2 whole word, 4 consecutive.
    #[napi]
    pub fn search_page(&self, index: u32, query: String, flags: Option<u32>) -> Result<NSCPdfPageMatches> {
        let mut out = PdfNativePageMatches::default();
        if let Some(query) = PdfNativeSearchQuery::new(&query, search_options(flags)) {
            self.read(|d| d.search_page(index, &query, &mut out))?.map_err(pdf_error)?;
        }
        out.page_index = index;
        Ok(page_matches(&out))
    }

    /// Searches every page on a background thread, starting at `startPage` and wrapping.
    /// `onProgress` receives batches of results; the last batch has `done` set.
    #[napi(ts_args_type = "query: string, flags: number | undefined | null, startPage: number | undefined | null, onProgress: (batch: NSCPdfSearchBatch) => void")]
    pub fn search(
        &self,
        query: String,
        flags: Option<u32>,
        start_page: Option<u32>,
        on_progress: Function<'_, crate::search::NSCPdfSearchBatch, Unknown<'static>>,
    ) -> Result<crate::search::NSCPdfSearch> {
        crate::search::start(self.inner.clone(), &query, search_options(flags), start_page.unwrap_or(0), on_progress)
    }

    #[napi]
    pub fn page_links(&self, index: u32) -> Result<Vec<NSCPdfLink>> {
        let mut links = Vec::new();
        self.read(|d| d.page_links(index, &mut links))?.map_err(pdf_error)?;
        Ok(links.iter().map(NSCPdfLink::from).collect())
    }

    #[napi]
    pub fn link_at_point(&self, index: u32, x: f64, y: f64) -> Result<Option<NSCPdfLink>> {
        Ok(self.read(|d| d.link_at_point(index, x as f32, y as f32))?.map_err(pdf_error)?.as_ref().map(NSCPdfLink::from))
    }

    /// `PDFLink[]` JSON with view-space rects and destinations.
    #[napi]
    pub fn links_json(&self, index: u32) -> Result<String> {
        self.read(|d| d.links_json(index))?.map_err(pdf_error)
    }

    /// `PDFLink` JSON for the link under the view-space point, if any.
    #[napi]
    pub fn link_at_json(&self, index: u32, x: f64, y: f64) -> Result<Option<String>> {
        self.read(|d| d.link_at_point_json(index, x as f32, y as f32))?.map_err(pdf_error)
    }

    /// `PDFOutlineItem[]` JSON with view-space destinations.
    #[napi]
    pub fn outline_json(&self) -> Result<String> {
        self.read(|d| d.outline_json())
    }

    #[napi]
    pub fn web_links(&self, index: u32) -> Result<Vec<NSCPdfWebLink>> {
        let mut links = Vec::new();
        self.read(|d| d.page_web_links(index, &mut links))?.map_err(pdf_error)?;
        Ok(links
            .into_iter()
            .map(|l| NSCPdfWebLink { rects: f32_list(flatten(&l.rects)), url: l.url, start: l.start, count: l.count })
            .collect())
    }

    /// The bookmark tree as JSON: `[{ title, kind, pageIndex, x, y, zoom, uri, open, children }]`.
    #[napi]
    pub fn outline(&self) -> Result<String> {
        let items = self.read(|d| d.outline())?;
        let json: Vec<OutlineJson> = items.iter().map(OutlineJson::from).collect();
        serde_json::to_string(&json).map_err(|e| Error::from_reason(e.to_string()))
    }

    #[napi]
    pub fn set_outline(&self, json: String) -> Result<()> {
        let items: Vec<OutlineJson> = serde_json::from_str(&json).map_err(|e| Error::from_reason(e.to_string()))?;
        let items = items.into_iter().map(PdfNativeOutlineItem::from).collect();
        self.write(|d| d.set_outline(items))?.map_err(pdf_error)
    }

    #[napi]
    pub fn metadata(&self) -> Result<String> {
        let m = self.read(|d| d.metadata())?;
        let json = MetadataJson {
            title: m.title,
            author: m.author,
            subject: m.subject,
            keywords: m.keywords,
            creator: m.creator,
            producer: m.producer,
            creation_date: m.creation_date,
            modification_date: m.modification_date,
        };
        serde_json::to_string(&json).map_err(|e| Error::from_reason(e.to_string()))
    }

    /// Sets the keys present in the JSON object; `null` removes a key.
    #[napi]
    pub fn set_metadata(&self, json: String) -> Result<()> {
        let value: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&json).map_err(|e| Error::from_reason(e.to_string()))?;
        self.write(|d| {
            for (key, value) in &value {
                let key = match key.as_str() {
                    "title" => PdfNativeMetadataKey::Title,
                    "author" => PdfNativeMetadataKey::Author,
                    "subject" => PdfNativeMetadataKey::Subject,
                    "keywords" => PdfNativeMetadataKey::Keywords,
                    "creator" => PdfNativeMetadataKey::Creator,
                    "producer" => PdfNativeMetadataKey::Producer,
                    "creationDate" => PdfNativeMetadataKey::CreationDate,
                    "modificationDate" => PdfNativeMetadataKey::ModificationDate,
                    _ => continue,
                };
                d.set_metadata_value(key, value.as_str()).map_err(pdf_error)?;
            }
            Ok(())
        })?
    }

    #[napi(getter)]
    pub fn permissions(&self) -> Result<u32> {
        self.read(|d| d.permissions())
    }

    #[napi(getter)]
    pub fn is_encrypted(&self) -> Result<bool> {
        self.read(|d| d.is_encrypted())
    }

    /// Renders a tile of the page rendered at `scale` pixels per point into `buffer`.
    /// `format`: 0 RGBA, 1 BGRA. `background`: 0xAARRGGBB. `flags`: 1 annotations (default),
    /// 2 LCD text, 4 grayscale, 8 limited image cache, 16 printing, 32 form fields.
    #[napi]
    pub fn render_tile(
        &self,
        index: u32,
        scale: f64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        mut buffer: Uint8Array,
        stride: Option<u32>,
        format: Option<u32>,
        background: Option<u32>,
        flags: Option<u32>,
    ) -> Result<()> {
        let options = render_options(format, background, flags);
        let stride = stride.map_or(width as usize * 4, |s| s as usize);
        let buffer = unsafe { buffer.as_mut() };
        self.read(|d| d.render_tile(index, scale as f32, x, y, width, height, stride, &options, buffer))?
            .map_err(pdf_error)
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn render_tile_async(
        &self,
        index: u32,
        scale: f64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        buffer: Uint8Array,
        stride: Option<u32>,
        format: Option<u32>,
        background: Option<u32>,
        flags: Option<u32>,
    ) -> AsyncTask<RenderTask> {
        let args = TileArgs {
            index,
            scale: scale as f32,
            x,
            y,
            width,
            height,
            stride: stride.map_or(width as usize * 4, |s| s as usize),
            options: render_options(format, background, flags),
        };
        AsyncTask::new(RenderTask { doc: self.inner.clone(), args, buffer })
    }

    /// Pixel [width, height] of the whole page at `scale`.
    #[napi]
    pub fn rendered_page_size(&self, index: u32, scale: f64) -> Result<Option<Vec<u32>>> {
        Ok(self.read(|d| d.rendered_page_size(index, scale as f32))?.map(|(w, h)| vec![w, h]))
    }

    /// Renders the page scaled to fit `maxWidth`×`maxHeight` into a tightly packed `buffer`
    /// (at least maxWidth * maxHeight * 4 bytes); returns the [width, height] used.
    #[napi]
    pub fn render_thumbnail(
        &self,
        index: u32,
        max_width: u32,
        max_height: u32,
        mut buffer: Uint8Array,
        format: Option<u32>,
        background: Option<u32>,
        flags: Option<u32>,
    ) -> Result<Vec<u32>> {
        let options = render_options(format, background, flags);
        let buffer = unsafe { buffer.as_mut() };
        let (w, h) = self.read(|d| d.render_thumbnail(index, max_width, max_height, &options, buffer))?.map_err(pdf_error)?;
        Ok(vec![w, h])
    }

    #[napi]
    pub fn thumbnail_size(&self, index: u32, max_width: u32, max_height: u32) -> Result<Option<Vec<u32>>> {
        Ok(self.read(|d| d.thumbnail_size(index, max_width, max_height))?.map(|(w, h)| vec![w, h]))
    }

    #[napi]
    pub fn insert_blank_page(&self, index: u32, width: f64, height: f64) -> Result<()> {
        self.write(|d| d.insert_blank_page(index, width as f32, height as f32))?.map_err(pdf_error)
    }

    #[napi]
    pub fn remove_page(&self, index: u32) -> Result<()> {
        self.write(|d| d.remove_page(index))?.map_err(pdf_error)
    }

    #[napi]
    pub fn remove_pages(&self, start: u32, count: u32) -> Result<()> {
        self.write(|d| d.remove_pages(start, count))?.map_err(pdf_error)
    }

    /// Absolute rotation in degrees (multiples of 90).
    #[napi]
    pub fn set_page_rotation(&self, index: u32, degrees: i32) -> Result<()> {
        self.write(|d| d.set_page_rotation(index, PdfNativePageRotation::from_degrees(degrees)))?.map_err(pdf_error)
    }

    #[napi]
    pub fn move_pages(&self, indices: &[u32], destination: u32) -> Result<()> {
        self.write(|d| d.move_pages(indices, destination))?.map_err(pdf_error)
    }

    #[napi]
    pub fn reorder_pages(&self, order: &[u32]) -> Result<()> {
        self.write(|d| d.reorder_pages(order))?.map_err(pdf_error)
    }

    /// Copies `pages` (all when omitted) of `source` to `insertAt`.
    #[napi]
    pub fn import_pages(&self, source: &NSCPdfDocument, pages: Option<&[u32]>, insert_at: Option<u32>) -> Result<()> {
        let pages = pages.map(<[u32]>::to_vec);
        self.inner
            .with_source(&source.inner, |target, source| {
                let insert_at = insert_at.unwrap_or_else(|| target.page_count());
                match source {
                    Some(source) => target.import_pages(source, pages.as_deref(), insert_at),
                    None => {
                        let all: Vec<u32> = (0..target.page_count()).collect();
                        let copy = target.extract_pages(pages.as_deref().unwrap_or(&all))?;
                        target.import_pages(&copy, None, insert_at)
                    }
                }
            })?
            .map_err(pdf_error)
    }

    #[napi]
    pub fn append_document(&self, source: &NSCPdfDocument) -> Result<()> {
        self.import_pages(source, None, None)
    }

    /// A new document holding copies of `pages`, in that order.
    #[napi]
    pub fn extract_pages(&self, pages: &[u32]) -> Result<NSCPdfDocument> {
        let doc = self.read(|d| d.extract_pages(pages))?.map_err(pdf_error)?;
        Ok(Self::wrap(doc, 0))
    }

    #[napi]
    pub fn add_uri_link(&self, index: u32, left: f64, top: f64, right: f64, bottom: f64, uri: String) -> Result<()> {
        let rect = PdfNativeRect::new(left as f32, top as f32, right as f32, bottom as f32);
        self.write(|d| d.add_uri_link(index, &rect, &uri))?.map_err(pdf_error)
    }

    #[napi]
    pub fn add_page_link(
        &self,
        index: u32,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
        page_index: u32,
        x: Option<f64>,
        y: Option<f64>,
        zoom: Option<f64>,
    ) -> Result<()> {
        let rect = PdfNativeRect::new(left as f32, top as f32, right as f32, bottom as f32);
        let destination = PdfNativeDestination { page_index, x: opt(x), y: opt(y), zoom: opt(zoom) };
        self.write(|d| d.add_page_link(index, &rect, destination))?.map_err(pdf_error)
    }

    #[napi]
    pub fn save(&self, options: Option<NSCPdfSaveOptions>) -> Result<Buffer> {
        let options = save_options(options);
        Ok(self.read(|d| d.save(&options))?.map_err(pdf_error)?.into())
    }

    #[napi(ts_return_type = "Promise<Buffer>")]
    pub fn save_async(&self, options: Option<NSCPdfSaveOptions>) -> AsyncTask<SaveTask> {
        AsyncTask::new(SaveTask { doc: self.inner.clone(), path: None, options: save_options(options) })
    }

    #[napi]
    pub fn save_to_path(&self, path: String, options: Option<NSCPdfSaveOptions>) -> Result<()> {
        let options = save_options(options);
        self.read(|d| d.save_to_path(&path, &options))?.map_err(pdf_error)
    }

    #[napi(ts_return_type = "Promise<void>")]
    pub fn save_to_path_async(&self, path: String, options: Option<NSCPdfSaveOptions>) -> AsyncTask<SaveTask> {
        AsyncTask::new(SaveTask { doc: self.inner.clone(), path: Some(path), options: save_options(options) })
    }
}

fn font_kind(encoding: &str) -> (bool, bool) {
    match encoding {
        "StandardEncoding" | "MacRomanEncoding" | "WinAnsiEncoding" => (false, false),
        _ => (true, true),
    }
}

fn opt(value: Option<f64>) -> Option<f32> {
    value.filter(|v| v.is_finite() && *v >= 0.).map(|v| v as f32)
}

fn color(r: u32, g: u32, b: u32, a: Option<u32>) -> (u8, u8, u8, u8) {
    (r.min(255) as u8, g.min(255) as u8, b.min(255) as u8, a.unwrap_or(255).min(255) as u8)
}

fn flatten(rects: &[PdfNativeRect]) -> Vec<f32> {
    let mut out = Vec::with_capacity(rects.len() * 4);
    for r in rects {
        push_rect(&mut out, r);
    }
    out
}

fn text_options(o: &[f64]) -> PdfNativeTextOptions {
    let angle = match o[2] as i32 {
        1 => PdfNativeRotationOrMatrix::rotation(o[3] as f32),
        2 => PdfNativeRotationOrMatrix::matrix(o[4] as f32, o[5] as f32, o[6] as f32, o[7] as f32, o[8] as f32, o[9] as f32),
        _ => PdfNativeRotationOrMatrix::default(),
    };
    PdfNativeTextOptions {
        align: PdfNativeTextAlignment::try_from(o[0] as i32).unwrap_or_default(),
        baseline: PdfNativeTextBaseline::try_from(o[1] as i32).unwrap_or_default(),
        angle,
        rotation_direction: PdfNativeRotationDirection::try_from(o[10] as i32).unwrap_or_default(),
        char_space: o[11].max(0.) as u32,
        horizontal_scale: o[12] as f32,
        line_height_factor: o[13] as f32,
        max_width: o[14].max(0.) as u32,
    }
}
