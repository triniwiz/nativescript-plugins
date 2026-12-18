mod common;

use common::*;
use pdf_core::document::{
    PdfNativeDocument, PdfNativeDocumentConfig, PdfNativeStyle, PdfNativeTextAlignment,
    PdfNativeTextOptions, PdfNativeUnit,
};
use pdf_core::pdfium_guard;
use pdf_core::types::*;
use std::time::Instant;

fn points_document() -> PdfNativeDocument<'static> {
    let mut config = PdfNativeDocumentConfig::default();
    config.set_units(PdfNativeUnit::Points);
    PdfNativeDocument::new(pdf(), config).unwrap()
}

fn render(doc: &PdfNativeDocument, index: u32) -> (Vec<u8>, usize) {
    let (w, h) = doc.rendered_page_size(index, 1.).unwrap();
    let stride = w as usize * 4;
    let mut buffer = vec![0u8; stride * h as usize];
    doc.render_tile(index, 1., 0, 0, w, h, stride, &Default::default(), &mut buffer)
        .unwrap();
    (buffer, stride)
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

#[test]
fn shapes_extend_down_from_their_top_left() {
    let _g = pdfium_guard();
    let mut doc = points_document();
    doc.set_fill_color(255, 0, 0, 255);
    doc.rect(100., 100., 50., 30., PdfNativeStyle::F).unwrap();
    doc.rounded_rect(300., 100., 60., 40., 5., 5., PdfNativeStyle::F)
        .unwrap();
    doc.add_image_raw(&[255, 0, 0, 255].repeat(4), 2, 2, 100., 300., Some(20.), Some(20.))
        .unwrap();

    let (pixels, stride) = render(&doc, 0);
    assert_eq!(pixel(&pixels, stride, 125, 115), RED, "inside rect");
    assert_eq!(pixel(&pixels, stride, 125, 90), WHITE, "above rect");
    assert_eq!(pixel(&pixels, stride, 125, 135), WHITE, "below rect");
    assert_eq!(pixel(&pixels, stride, 330, 135), RED, "inside rounded rect");
    assert_eq!(pixel(&pixels, stride, 330, 90), WHITE, "above rounded rect");
    assert_eq!(pixel(&pixels, stride, 110, 310), RED, "inside image");
    assert_eq!(pixel(&pixels, stride, 110, 295), WHITE, "above image");
}

#[test]
fn wrapped_text_reports_each_line() {
    let _g = pdfium_guard();
    let mut doc = points_document();
    doc.set_font_size(12.);
    let options = PdfNativeTextOptions {
        max_width: 80,
        line_height_factor: 1.5,
        ..Default::default()
    };
    doc.add_text("one two three four five six seven", 50., 100., options)
        .unwrap();
    let mut lines = Vec::new();
    let count = doc.last_text_bounds(&mut lines).unwrap();
    assert!(count >= 3, "{lines:?}");
    for pair in lines.windows(2) {
        assert!((pair[1].bottom - pair[0].bottom - 18.).abs() < 0.5, "{lines:?}");
        assert!(pair[0].width() <= 81.);
    }
    for rect in &lines {
        assert!(rect.left >= 49. && rect.left < 52.);
        doc.add_uri_link(0, rect, "https://example.com/").unwrap();
    }

    doc.add_text("first\nsecond", 50., 300., Default::default())
        .unwrap();
    assert_eq!(doc.last_text_bounds(&mut lines).unwrap(), 2);

    let justified = PdfNativeTextOptions {
        max_width: 100,
        align: PdfNativeTextAlignment::Justify,
        ..Default::default()
    };
    doc.add_text("a b c d e f g h i j k l m n o p q r s t", 50., 400., justified)
        .unwrap();
    doc.last_text_bounds(&mut lines).unwrap();
    assert!(lines.len() >= 2);
    assert!((lines[0].right - 150.).abs() < 2., "justified line spans max_width: {lines:?}");

    let saved = pdf()
        .load_from_vec(doc.save_to_bytes().unwrap(), None)
        .unwrap();
    let mut links = Vec::new();
    assert_eq!(saved.page_links(0, &mut links).unwrap(), count);
    assert!(saved.page_text(0).unwrap().contains("seven"));
}

#[test]
fn drawing_survives_page_switches_and_saves() {
    let _g = pdfium_guard();
    let mut doc = pdf().load_from_vec(rich_fixture(), None).unwrap();
    doc.set_page(0);
    doc.add_text("Alpha", 20., 20., Default::default()).unwrap();
    doc.set_page(2);
    doc.add_text("Beta", 20., 20., Default::default()).unwrap();
    doc.set_page(0);
    doc.add_text("Gamma", 20., 30., Default::default()).unwrap();
    assert!(doc.page_text(0).unwrap().contains("Gamma"), "reads see unsaved drawing");

    let saved = pdf()
        .load_from_vec(doc.save_to_bytes().unwrap(), None)
        .unwrap();
    let first = saved.page_text(0).unwrap();
    assert!(first.contains("Alpha") && first.contains("Gamma") && first.contains("Hello"));
    assert!(saved.page_text(2).unwrap().contains("Beta"));
}

#[test]
fn stamping_large_documents_regenerates_only_touched_pages() {
    let _g = pdfium_guard();
    let path = temp_path("stamp.pdf");
    std::fs::write(&path, large_fixture(2000, 0)).unwrap();
    let mut doc = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
    let start = Instant::now();
    for page in [0u32, 500, 1000, 1999] {
        doc.set_page(page);
        for i in 0..20 {
            doc.add_text("STAMP", 20., 20. + i as f32 * 5., Default::default())
                .unwrap();
            doc.rect(10., 10., 50., 20., PdfNativeStyle::S).unwrap();
        }
    }
    let bytes = doc.save_to_bytes().unwrap();
    let elapsed = start.elapsed();
    assert!(elapsed.as_secs_f32() < 5., "{elapsed:?}");
    let saved = pdf().load_from_vec(bytes, None).unwrap();
    assert!(saved.page_text(1999).unwrap().contains("STAMP"));
    assert!(!saved.page_text(1998).unwrap().contains("STAMP"));
}

#[test]
fn units_apply_to_inputs_and_page_sizes() {
    let _g = pdfium_guard();
    let mut doc = pdf().load_from_vec(rich_fixture(), None).unwrap();
    assert_eq!(doc.unit(), PdfNativeUnit::Mm, "opened documents default to millimetres");
    assert!((doc.current_page_width() - 215.9).abs() < 0.01);
    doc.set_units(PdfNativeUnit::Points);
    assert!((doc.current_page_width() - 612.).abs() < 0.01);

    doc.set_page(2);
    doc.add_uri_link(2, &PdfNativeRect::new(300., 400., 400., 420.), "https://example.com/u")
        .unwrap();
    let hit = doc.link_at_point(2, 350., 410.).unwrap().unwrap();
    assert_eq!(hit.rect, PdfNativeRect::new(300., 400., 400., 420.));
    assert!(doc.link_at_point(2, 350., 430.).unwrap().is_none());
}

fn object_stream_copy(bytes: &[u8]) -> Vec<u8> {
    let mut document = lopdf::Document::load_mem(bytes).unwrap();
    let mut out = Vec::new();
    document
        .save_with_options(
            &mut out,
            lopdf::SaveOptions::builder()
                .use_object_streams(true)
                .use_xref_streams(true)
                .build(),
        )
        .unwrap();
    out
}

#[test]
fn destinations_from_the_page_tree_match_loaded_pages() {
    let _g = pdfium_guard();
    for (name, bytes) in [
        ("tree.pdf", rich_fixture()),
        ("tree-objstm.pdf", object_stream_copy(&rich_fixture())),
    ] {
        let path = temp_path(name);
        std::fs::write(&path, &bytes).unwrap();
        let streamed = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
        let loaded = pdf().load_from_vec(bytes, None).unwrap();
        assert_eq!(streamed.outline_json(), loaded.outline_json(), "{name}");
        for page in 0..loaded.page_count() {
            assert_eq!(streamed.links_json(page).unwrap(), loaded.links_json(page).unwrap());
            assert_eq!(
                streamed.page_to_view(page, 50., 60.).unwrap(),
                loaded.page_to_view(page, 50., 60.).unwrap()
            );
        }
    }
}

#[test]
fn outline_with_many_destinations_is_fast() {
    let _g = pdfium_guard();
    const PAGES: usize = 1500;
    let mut raw = RawPdf::default();
    let catalog = raw.reserve();
    let pages = raw.reserve();
    let outlines = raw.reserve();
    let font = raw.add("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    let mut kids = Vec::with_capacity(PAGES);
    for i in 0..PAGES {
        let mut content = String::new();
        for line in 0..60 {
            content.push_str(&format!("BT /F1 9 Tf 40 {} Td (Line {line} of page {i}) Tj ET\n", 760 - line * 12));
        }
        let contents = raw.add_stream("", content.as_bytes());
        let rotate = if i % 7 == 3 { " /Rotate 90" } else { "" };
        kids.push(raw.add(format!(
            "<< /Type /Page /Parent {pages} 0 R /CropBox [10 20 600 780]{rotate} /Resources << /Font << /F1 {font} 0 R >> >> /Contents {contents} 0 R >>"
        )));
    }
    let items: Vec<usize> = (0..PAGES).map(|_| raw.reserve()).collect();
    for (i, &item) in items.iter().enumerate() {
        let prev = if i > 0 { format!(" /Prev {} 0 R", items[i - 1]) } else { String::new() };
        let next = items.get(i + 1).map(|n| format!(" /Next {n} 0 R")).unwrap_or_default();
        raw.set(
            item,
            format!("<< /Title (Item {i}) /Parent {outlines} 0 R{prev}{next} /Dest [{} 0 R /XYZ 72 700 0] >>", kids[i]),
        );
    }
    raw.set(
        outlines,
        format!("<< /Type /Outlines /First {} 0 R /Last {} 0 R /Count {PAGES} >>", items[0], items[PAGES - 1]),
    );
    let kid_refs: Vec<String> = kids.iter().map(|k| format!("{k} 0 R")).collect();
    raw.set(
        pages,
        format!("<< /Type /Pages /MediaBox [0 0 612 792] /Kids [{}] /Count {PAGES} >>", kid_refs.join(" ")),
    );
    raw.set(catalog, format!("<< /Type /Catalog /Pages {pages} 0 R /Outlines {outlines} 0 R >>"));
    let bytes = raw.finish(catalog, None);
    let path = temp_path("outline-many.pdf");
    std::fs::write(&path, &bytes).unwrap();

    let streamed = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
    let start = Instant::now();
    let fast = streamed.outline_json();
    let fast_time = start.elapsed();
    let loaded = pdf().load_from_vec(bytes, None).unwrap();
    let start = Instant::now();
    let slow = loaded.outline_json();
    let slow_time = start.elapsed();
    assert_eq!(fast, slow);
    assert!(fast.contains("\"x\":62,\"y\":80"), "crop box origin applied");
    assert!(
        fast_time < slow_time,
        "page tree read ({fast_time:?}) beats loading pages ({slow_time:?})"
    );
}
