#![allow(dead_code)]

use pdf_core::PdfNative;
use std::path::PathBuf;
use std::sync::OnceLock;

pub fn pdfium_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("PDFIUM_LIB_PATH") {
        return PathBuf::from(path);
    }
    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "mac-arm64",
        ("macos", "x86_64") => "mac-x64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        ("windows", "x86_64") => "win-x64",
        (os, arch) => panic!("no PDFium build configured for {os}-{arch}"),
    };
    let sub = if cfg!(windows) { "bin" } else { "lib" };
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../target/pdfium")
        .join(platform)
        .join(sub)
}

pub fn pdf() -> &'static PdfNative {
    static PDF: OnceLock<PdfNative> = OnceLock::new();
    PDF.get_or_init(|| {
        let dir = pdfium_dir();
        PdfNative::with_library_path(&dir).unwrap_or_else(|e| {
            panic!(
                "PDFium not found in {} ({e:?}); run src-native/pdf-native/fetch-pdfium.sh or set PDFIUM_LIB_PATH",
                dir.display()
            )
        })
    })
}

/// Minimal PDF writer for fixtures with exact control over the object graph.
#[derive(Default)]
pub struct RawPdf {
    objects: Vec<Vec<u8>>,
}

impl RawPdf {
    pub fn reserve(&mut self) -> usize {
        self.objects.push(Vec::new());
        self.objects.len()
    }

    pub fn set(&mut self, id: usize, body: impl Into<Vec<u8>>) {
        self.objects[id - 1] = body.into();
    }

    pub fn add(&mut self, body: impl Into<Vec<u8>>) -> usize {
        let id = self.reserve();
        self.set(id, body);
        id
    }

    pub fn add_stream(&mut self, dict: &str, data: &[u8]) -> usize {
        let mut body = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        body.extend_from_slice(data);
        body.extend_from_slice(b"\nendstream");
        self.add(body)
    }

    pub fn finish(&self, root: usize, info: Option<usize>) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(self.objects.len());
        for (i, body) in self.objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        let info = info.map(|i| format!(" /Info {i} 0 R")).unwrap_or_default();
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root {root} 0 R{info} /ID [<00112233445566778899AABBCCDDEEFF> <00112233445566778899AABBCCDDEEFF>] >>\nstartxref\n{xref}\n%%EOF\n",
                self.objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

pub fn text_content(lines: &[(f32, f32, f32, &str)]) -> Vec<u8> {
    let mut content = String::new();
    for (x, y, size, text) in lines {
        content.push_str(&format!("BT /F1 {size} Tf {x} {y} Td ({text}) Tj ET\n"));
    }
    content.into_bytes()
}

/// Three pages:
/// 0: 612x792, text with "needle" three times, a URI link, a GoTo link to page 2 and a URL in text.
/// 1: crop box [10 20 602 772] and /Rotate 90, a black 50x50 square at the crop box origin.
/// 2: plain page with a red square at (100, 100).
/// Also carries an outline, page labels (i, ii, A-1) and a full Info dictionary.
pub fn rich_fixture() -> Vec<u8> {
    let mut pdf = RawPdf::default();
    let catalog = pdf.reserve();
    let pages = pdf.reserve();
    let font = pdf
        .add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    let page_ids: Vec<usize> = (0..3).map(|_| pdf.reserve()).collect();

    let content0 = pdf.add_stream(
        "",
        &text_content(&[
            (72., 700., 24., "Hello World search needle"),
            (72., 650., 24., "second line needle Needle"),
            (72., 500., 12., "Visit https://nativescript.org today"),
        ]),
    );
    let uri_link = pdf.add(
        "<< /Type /Annot /Subtype /Link /Rect [72 600 200 620] /Border [0 0 0] /A << /S /URI /URI (https://example.com/) >> >>",
    );
    let goto_link = pdf.add(format!(
        "<< /Type /Annot /Subtype /Link /Rect [72 550 200 570] /Border [0 0 0] /Dest [{} 0 R /XYZ 15 700 2] >>",
        page_ids[2]
    ));
    pdf.set(
        page_ids[0],
        format!(
            "<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {content0} 0 R /Annots [{uri_link} 0 R {goto_link} 0 R] >>"
        ),
    );

    let content1 = pdf.add_stream(
        "",
        b"0 0 0 rg 10 20 50 50 re f\nBT /F1 18 Tf 100 400 Td (Rotated page) Tj ET\n",
    );
    pdf.set(
        page_ids[1],
        format!(
            "<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /CropBox [10 20 602 772] /Rotate 90 /Resources << /Font << /F1 {font} 0 R >> >> /Contents {content1} 0 R >>"
        ),
    );

    let content2 = pdf.add_stream(
        "",
        b"1 0 0 rg 100 100 50 50 re f\nBT /F1 18 Tf 72 700 Td (third page) Tj ET\n",
    );
    pdf.set(
        page_ids[2],
        format!(
            "<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {content2} 0 R >>"
        ),
    );

    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    pdf.set(pages, format!("<< /Type /Pages /Kids [{kids}] /Count 3 >>"));

    let outlines = pdf.reserve();
    let ch1 = pdf.reserve();
    let sec11 = pdf.reserve();
    let ch2 = pdf.reserve();
    let ch3 = pdf.reserve();
    pdf.set(
        outlines,
        format!("<< /Type /Outlines /First {ch1} 0 R /Last {ch3} 0 R /Count 4 >>"),
    );
    pdf.set(
        ch1,
        format!(
            "<< /Title (Chapter 1) /Parent {outlines} 0 R /Next {ch2} 0 R /First {sec11} 0 R /Last {sec11} 0 R /Count 1 /Dest [{} 0 R /XYZ 0 700 0] >>",
            page_ids[0]
        ),
    );
    pdf.set(
        sec11,
        format!(
            "<< /Title (Section 1.1) /Parent {ch1} 0 R /Dest [{} 0 R /FitH 500] >>",
            page_ids[1]
        ),
    );
    pdf.set(
        ch2,
        format!(
            "<< /Title <FEFF0043006800E2007000EE00740072006500200032> /Parent {outlines} 0 R /Prev {ch1} 0 R /Next {ch3} 0 R /A << /S /URI /URI (https://example.com/ch2) >> >>"
        ),
    );
    pdf.set(
        ch3,
        format!(
            "<< /Title (Chapter 3) /Parent {outlines} 0 R /Prev {ch2} 0 R /Dest [{} 0 R /Fit] >>",
            page_ids[2]
        ),
    );

    pdf.set(
        catalog,
        format!(
            "<< /Type /Catalog /Pages {pages} 0 R /Outlines {outlines} 0 R /PageLabels << /Nums [0 << /S /r >> 2 << /S /D /P (A-) /St 1 >>] >> >>"
        ),
    );
    let info = pdf.add(
        "<< /Title (Fixture Title) /Author (Tester) /Subject (Subject line) /Keywords (a, b) /Creator (raw writer) /Producer (tests) /CreationDate (D:20240102030405+05'30') /ModDate (D:20240203040506Z) >>",
    );
    pdf.finish(catalog, Some(info))
}

/// `pages` pages of `filler` bytes of content-stream comments each, with "needle N" text on
/// every 10th page.
pub fn large_fixture(pages: usize, filler: usize) -> Vec<u8> {
    let mut pdf = RawPdf::default();
    let catalog = pdf.reserve();
    let pages_id = pdf.reserve();
    let font = pdf.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    let mut kids = String::with_capacity(pages * 10);
    let mut comment = Vec::with_capacity(filler + 2);
    comment.extend_from_slice(b"% ");
    comment.extend(std::iter::repeat_n(b'x', filler));
    comment.push(b'\n');
    for i in 0..pages {
        let mut content = comment.clone();
        let text = if i % 10 == 0 {
            format!("Page {i} needle {i}")
        } else {
            format!("Page {i} plain")
        };
        content.extend_from_slice(&text_content(&[(72., 700., 14., &text)]));
        let content_id = pdf.add_stream("", &content);
        let page = pdf.add(format!(
            "<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {content_id} 0 R >>"
        ));
        kids.push_str(&format!("{page} 0 R "));
    }
    pdf.set(
        pages_id,
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
    );
    pdf.set(
        catalog,
        format!("<< /Type /Catalog /Pages {pages_id} 0 R >>"),
    );
    pdf.finish(catalog, None)
}

pub fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("pdf-core-tests");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(format!("{}-{name}", std::process::id()))
}

pub fn rss_bytes() -> Option<u64> {
    let out = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .ok()
        .map(|kb| kb * 1024)
}

pub fn pixel(buffer: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let i = y * stride + x * 4;
    [buffer[i], buffer[i + 1], buffer[i + 2], buffer[i + 3]]
}

/// One 612x792 page with a text field widget whose appearance fills [100 600 300 650] green and
/// a square annotation filling [100 400 200 500] blue.
pub fn form_fixture() -> Vec<u8> {
    let mut pdf = RawPdf::default();
    let catalog = pdf.reserve();
    let pages = pdf.reserve();
    let page = pdf.reserve();
    let widget = pdf.reserve();
    let widget_ap = pdf.add_stream("/Type /XObject /Subtype /Form /BBox [0 0 200 50]", b"0 1 0 rg 0 0 200 50 re f");
    let square_ap = pdf.add_stream("/Type /XObject /Subtype /Form /BBox [0 0 100 100]", b"0 0 1 rg 0 0 100 100 re f");
    let square = pdf.add(format!("<< /Type /Annot /Subtype /Square /Rect [100 400 200 500] /F 4 /AP << /N {square_ap} 0 R >> >>"));
    let contents = pdf.add_stream("", b"");
    pdf.set(catalog, format!("<< /Type /Catalog /Pages {pages} 0 R /AcroForm << /Fields [{widget} 0 R] >> >>"));
    pdf.set(pages, format!("<< /Type /Pages /Kids [{page} 0 R] /Count 1 >>"));
    pdf.set(page, format!("<< /Type /Page /Parent {pages} 0 R /MediaBox [0 0 612 792] /Annots [{widget} 0 R {square} 0 R] /Contents {contents} 0 R >>"));
    pdf.set(widget, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (x) /Rect [100 600 300 650] /F 4 /P {page} 0 R /AP << /N {widget_ap} 0 R >> /DA (/Helv 12 Tf 0 g) >>"));
    pdf.finish(catalog, None)
}
