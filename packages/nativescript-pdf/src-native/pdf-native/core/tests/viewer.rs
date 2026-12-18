mod common;

use common::*;
use pdf_core::pdfium_guard;
use pdf_core::types::*;
use pdf_core::viewer::{PdfNativeSearch, PdfNativeSearchQuery};
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};

fn approx(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn loads_from_every_source() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let pdf = pdf();

    assert_eq!(pdf.load_from_bytes(&bytes, None).unwrap().page_count(), 3);
    assert_eq!(
        pdf.load_from_vec(bytes.clone(), None).unwrap().page_count(),
        3
    );
    assert_eq!(pdf.load_from_slice(&bytes, None).unwrap().page_count(), 3);
    assert_eq!(
        pdf.load_from_reader(Cursor::new(bytes.clone()), None)
            .unwrap()
            .page_count(),
        3
    );

    let path = temp_path("load.pdf");
    std::fs::write(&path, &bytes).unwrap();
    let doc = pdf.load_from_path(path.to_str().unwrap(), None).unwrap();
    assert_eq!(doc.page_count(), 3);
    assert_eq!(doc.count(), 3);
    drop(doc);
    std::fs::remove_file(path).unwrap();

    assert!(pdf.load_from_bytes(b"not a pdf", None).is_err());
}

#[test]
fn page_sizes_rotation_and_labels() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    assert_eq!(
        doc.page_size(0),
        Some(PdfNativeSize {
            width: 612.,
            height: 792.
        })
    );
    assert_eq!(
        doc.page_size(1),
        Some(PdfNativeSize {
            width: 752.,
            height: 592.
        })
    );
    assert_eq!(doc.page_size(3), None);

    let mut sizes = Vec::new();
    doc.page_sizes(&mut sizes);
    assert_eq!(sizes.len(), 3);
    let info = doc.pages_info();
    assert_eq!(info[1].width, 752.);
    assert_eq!(info[1].height, 592.);
    assert_eq!(doc.page_width_point(1), 752.);
    assert_eq!(doc.page_height_px(0, 2.), 1584.);

    assert_eq!(doc.page_rotation(0).unwrap(), PdfNativePageRotation::None);
    assert_eq!(doc.page_rotation(1).unwrap(), PdfNativePageRotation::Cw90);

    assert_eq!(doc.page_label(0).as_deref(), Some("i"));
    assert_eq!(doc.page_label(1).as_deref(), Some("ii"));
    assert_eq!(doc.page_label(2).as_deref(), Some("A-1"));
}

#[test]
fn view_geometry_follows_crop_box_and_rotation() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    assert_eq!(doc.page_to_view(0, 72., 700.).unwrap(), (72., 92.));
    assert_eq!(doc.view_to_page(0, 72., 92.).unwrap(), (72., 700.));

    // Rotate 90 with crop origin (10, 20): the crop box's bottom-left corner is displayed top-left.
    assert_eq!(doc.page_to_view(1, 10., 20.).unwrap(), (0., 0.));
    assert_eq!(doc.page_to_view(1, 10., 772.).unwrap(), (752., 0.));
    assert_eq!(doc.page_to_view(1, 602., 20.).unwrap(), (0., 592.));
    for (x, y) in [(15., 33.), (300., 400.), (601., 771.)] {
        let (vx, vy) = doc.page_to_view(1, x, y).unwrap();
        assert_eq!(doc.view_to_page(1, vx, vy).unwrap(), (x, y));
    }

    let mut buffer = vec![0u8; 100 * 100 * 4];
    doc.render_tile(
        1,
        1.,
        0,
        0,
        100,
        100,
        400,
        &PdfNativeRenderOptions::default(),
        &mut buffer,
    )
    .unwrap();
    assert_eq!(pixel(&buffer, 400, 25, 25), [0, 0, 0, 255]);
    assert_eq!(pixel(&buffer, 400, 75, 75), [255, 255, 255, 255]);
}

#[test]
fn text_extraction_and_selection_geometry() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    let text = doc.page_text(0).unwrap();
    assert!(text.starts_with("Hello World search needle"), "{text:?}");
    assert!(text.contains("second line needle Needle"));
    let chars = doc.char_count(0).unwrap();
    assert_eq!(chars as usize, text.encode_utf16().count());
    assert_eq!(doc.text_range(0, 6, 5).unwrap(), "World");
    assert_eq!(
        doc.text_range(0, chars - 5, 100).unwrap(),
        &text[text.len() - 5..]
    );
    assert_eq!(doc.text_range(0, chars + 10, 3).unwrap(), "");

    let h = doc.char_box(0, 0).unwrap().unwrap();
    assert!(approx(h.left, 72., 2.), "{h:?}");
    assert!(h.top < 92. && h.bottom > 84., "{h:?}");
    let probe_y = (h.top + h.bottom) / 2.;
    assert_eq!(
        doc.char_index_at_point(0, h.left + 2., probe_y, 1.)
            .unwrap(),
        Some(0)
    );
    assert_eq!(doc.char_index_at_point(0, 500., 300., 1.).unwrap(), None);

    let mut boxes = Vec::new();
    assert_eq!(doc.char_boxes(0, &mut boxes).unwrap(), chars as usize);
    assert_eq!(boxes[0], h);

    let mut rects = Vec::new();
    assert_eq!(doc.text_rects(0, 0, 11, &mut rects).unwrap(), 1);
    assert!(approx(rects[0].left, 72., 2.) && rects[0].right > rects[0].left);
    let line2 = text.find("second").unwrap() as u32;
    doc.text_rects(0, 6, line2 - 6 + 6, &mut rects).unwrap();
    assert_eq!(
        rects.len(),
        2,
        "selection spanning two lines yields one rect per line"
    );

    let world = doc.word_at(0, 8).unwrap().unwrap();
    assert_eq!(world, PdfNativeTextSpan { start: 6, count: 5 });
    assert_eq!(doc.word_at(0, 5).unwrap(), None);

    let mut words = Vec::new();
    doc.word_boxes(0, &mut words).unwrap();
    assert_eq!(&words[0].start, &0);
    assert_eq!(words[0].count, 5);
    assert!(
        words
            .iter()
            .any(|w| doc.text_range(0, w.start, w.count).unwrap() == "nativescript")
    );

    let clip = PdfNativeRect::new(h.left - 1., h.top - 1., h.left + 70., h.bottom + 1.);
    assert!(doc.text_in_rect(0, &clip).unwrap().starts_with("Hello"));

    assert!(doc.page_text(1).unwrap().contains("Rotated page"));
}

#[test]
fn page_search_with_options() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let mut out = PdfNativePageMatches::default();

    let any_case = PdfNativeSearchQuery::new("needle", Default::default()).unwrap();
    assert_eq!(doc.search_page(0, &any_case, &mut out).unwrap(), 3);
    assert_eq!(out.page_index, 0);
    let first = out.matches[0];
    assert_eq!(
        doc.text_range(0, first.start, first.count).unwrap(),
        "needle"
    );
    let rect = out.rects_for(&first)[0];
    assert!(
        rect.width() > 10. && rect.top > 60. && rect.bottom < 100.,
        "{rect:?}"
    );

    let case = PdfNativeSearchOptions {
        match_case: true,
        ..Default::default()
    };
    let upper = PdfNativeSearchQuery::new("Needle", case).unwrap();
    assert_eq!(doc.search_page(0, &upper, &mut out).unwrap(), 1);

    let partial = PdfNativeSearchQuery::new("need", Default::default()).unwrap();
    assert_eq!(doc.search_page(0, &partial, &mut out).unwrap(), 3);
    let whole = PdfNativeSearchOptions {
        whole_word: true,
        ..Default::default()
    };
    let whole = PdfNativeSearchQuery::new("need", whole).unwrap();
    assert_eq!(doc.search_page(0, &whole, &mut out).unwrap(), 0);
    assert!(out.is_empty());

    assert!(PdfNativeSearchQuery::new("", Default::default()).is_none());
    assert!(doc.search_page(9, &any_case, &mut out).is_err());
}

#[test]
fn document_search_streams_and_cancels() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let query = PdfNativeSearchQuery::new("page", Default::default()).unwrap();

    let mut visited = Vec::new();
    let summary = doc.search(&query, 1, None, |page| {
        visited.push((page.page_index, page.len()));
        true
    });
    assert_eq!(visited, vec![(1, 1), (2, 1), (0, 0)]);
    assert_eq!(
        summary,
        PdfNativeSearchSummary {
            pages_searched: 3,
            total_matches: 2,
            cancelled: false
        }
    );

    let summary = doc.search(&query, 0, None, |_| false);
    assert_eq!(summary.pages_searched, 1);
    assert!(summary.cancelled);

    let cancel = AtomicBool::new(true);
    let summary = doc.search(&query, 0, Some(&cancel), |_| true);
    assert_eq!(summary.pages_searched, 0);
    assert!(summary.cancelled);

    let mut cursor = PdfNativeSearch::new(query, 2, doc.page_count());
    let mut out = PdfNativePageMatches::default();
    let mut order = Vec::new();
    while let Some(page) = cursor.next_page(&doc, &mut out) {
        order.push(page);
    }
    assert_eq!(order, vec![2, 0, 1]);
    assert!(cursor.is_finished());
    assert_eq!(cursor.total_matches(), 2);
}

#[test]
fn links_and_hit_testing() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    let mut links = Vec::new();
    assert_eq!(doc.page_links(0, &mut links).unwrap(), 2);
    assert_eq!(links[0].rect, PdfNativeRect::new(72., 172., 200., 192.));
    assert_eq!(
        links[0].target,
        PdfNativeLinkTarget::Uri("https://example.com/".into())
    );
    assert_eq!(
        links[1].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination {
            page_index: 2,
            x: Some(15.),
            y: Some(700.),
            zoom: Some(2.)
        })
    );

    let hit = doc.link_at_point(0, 100., 180.).unwrap().unwrap();
    assert_eq!(hit.target, links[0].target);
    assert!(doc.has_link_at_point(0, 100., 230.).unwrap());
    assert!(!doc.has_link_at_point(0, 400., 400.).unwrap());
    assert!(doc.link_at_point(0, 400., 400.).unwrap().is_none());
    assert_eq!(doc.page_links(2, &mut links).unwrap(), 0);

    if let PdfNativeLinkTarget::Destination(d) =
        &doc.link_at_point(0, 100., 230.).unwrap().unwrap().target
    {
        assert_eq!(
            doc.page_to_view(d.page_index, d.x.unwrap(), d.y.unwrap())
                .unwrap(),
            (15., 92.)
        );
    } else {
        panic!("expected destination");
    }

    let mut web = Vec::new();
    assert_eq!(doc.page_web_links(0, &mut web).unwrap(), 1);
    assert_eq!(web[0].url, "https://nativescript.org");
    assert_eq!(web[0].rects.len(), 1);
    assert_eq!(
        doc.text_range(0, web[0].start, web[0].count).unwrap(),
        "https://nativescript.org"
    );
}

#[test]
fn outline_tree() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let outline = doc.outline();

    assert_eq!(outline.len(), 3);
    assert_eq!(outline[0].title, "Chapter 1");
    assert!(outline[0].open);
    assert_eq!(
        outline[0].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination {
            page_index: 0,
            x: Some(0.),
            y: Some(700.),
            zoom: None
        })
    );
    assert_eq!(outline[0].children.len(), 1);
    assert_eq!(outline[0].children[0].title, "Section 1.1");
    assert_eq!(
        outline[0].children[0].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination {
            page_index: 1,
            x: None,
            y: Some(500.),
            zoom: None
        })
    );
    assert_eq!(outline[1].title, "Châpître 2");
    assert_eq!(
        outline[1].target,
        PdfNativeLinkTarget::Uri("https://example.com/ch2".into())
    );
    assert_eq!(
        outline[2].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination::page(2))
    );
}

#[test]
fn metadata_and_security_read() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let metadata = doc.metadata();

    assert_eq!(metadata.title.as_deref(), Some("Fixture Title"));
    assert_eq!(metadata.author.as_deref(), Some("Tester"));
    assert_eq!(metadata.subject.as_deref(), Some("Subject line"));
    assert_eq!(metadata.keywords.as_deref(), Some("a, b"));
    assert_eq!(metadata.creator.as_deref(), Some("raw writer"));
    assert_eq!(metadata.producer.as_deref(), Some("tests"));
    assert_eq!(
        metadata.creation_date.as_deref(),
        Some("D:20240102030405+05'30'")
    );
    assert_eq!(
        doc.metadata_value(PdfNativeMetadataKey::ModificationDate)
            .as_deref(),
        Some("D:20240203040506Z")
    );

    let date = PdfNativeDate::parse(metadata.creation_date.as_deref().unwrap()).unwrap();
    assert_eq!(
        date,
        PdfNativeDate {
            year: 2024,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
            utc_offset_minutes: 330
        }
    );
    assert_eq!(date.to_pdf_string(), "D:20240102030405+05'30'");
    assert_eq!(PdfNativeDate::parse("D:2023").unwrap().month, 1);
    assert!(PdfNativeDate::parse("garbage").is_none());

    assert!(!doc.is_encrypted());
    assert_eq!(doc.permissions() & permissions::ALL, permissions::ALL);
}

#[test]
fn tile_thumbnail_and_pixel_formats() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    assert_eq!(doc.rendered_page_size(2, 2.), Some((1224, 1584)));

    // Red square spans view (100..150, 642..692); at scale 2 it covers pixels (200..300, 1284..1384).
    let mut tile = vec![0u8; 100 * 100 * 4];
    let rgba = PdfNativeRenderOptions::default();
    doc.render_tile(2, 2., 200, 1284, 100, 100, 400, &rgba, &mut tile)
        .unwrap();
    assert_eq!(pixel(&tile, 400, 50, 50), [255, 0, 0, 255]);
    let bgra = PdfNativeRenderOptions {
        format: PdfNativePixelFormat::Bgra,
        ..Default::default()
    };
    doc.render_tile(2, 2., 200, 1284, 100, 100, 400, &bgra, &mut tile)
        .unwrap();
    assert_eq!(pixel(&tile, 400, 50, 50), [0, 0, 255, 255]);

    let mut padded = vec![7u8; 512 * 10];
    doc.render_tile(2, 2., 150, 1284, 100, 10, 512, &rgba, &mut padded)
        .unwrap();
    assert_eq!(pixel(&padded, 512, 10, 5), [255, 255, 255, 255]);
    assert_eq!(pixel(&padded, 512, 90, 5), [255, 0, 0, 255]);
    assert_eq!(padded[500], 7, "bytes past the row are untouched");

    let background = PdfNativeRenderOptions {
        background: Some(0xFF00_00FF),
        ..Default::default()
    };
    doc.render_tile(2, 1., 0, 0, 10, 10, 40, &background, &mut tile)
        .unwrap();
    assert_eq!(pixel(&tile, 40, 1, 1), [0, 0, 255, 255]);

    let mut ink = vec![0u8; 200 * 30 * 4];
    doc.render_tile(0, 1., 72, 70, 200, 30, 800, &rgba, &mut ink)
        .unwrap();
    assert!(
        ink.chunks_exact(4).any(|p| p[0] < 100),
        "text renders dark pixels"
    );

    assert!(
        doc.render_tile(0, 1., 0, 0, 10, 10, 40, &rgba, &mut [0u8; 100])
            .is_err()
    );
    assert!(
        doc.render_tile(0, 1., 0, 0, 10, 10, 20, &rgba, &mut tile)
            .is_err()
    );
    assert!(
        doc.render_tile(7, 1., 0, 0, 10, 10, 40, &rgba, &mut tile)
            .is_err()
    );

    assert_eq!(doc.thumbnail_size(0, 100, 100), Some((77, 100)));
    assert_eq!(doc.thumbnail_size(1, 100, 100), Some((100, 79)));
    let mut thumb = vec![0u8; 100 * 100 * 4];
    assert_eq!(
        doc.render_thumbnail(2, 100, 100, &rgba, &mut thumb)
            .unwrap(),
        (77, 100)
    );
    let red = thumb[..77 * 100 * 4]
        .chunks_exact(4)
        .filter(|p| p == &[255, 0, 0, 255])
        .count();
    assert!(red > 20, "thumbnail contains the red square ({red} px)");
}

#[test]
fn new_render_matches_existing_tile_api() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let (w, h, legacy) = doc.render_to_buffer(2, 612, 792, false, false).unwrap();
    let mut buffer = vec![0u8; (w * h * 4) as usize];
    doc.render_tile(
        2,
        1.,
        0,
        0,
        w,
        h,
        w as usize * 4,
        &Default::default(),
        &mut buffer,
    )
    .unwrap();
    assert_eq!(
        pixel(&legacy, w as usize * 4, 125, 667),
        pixel(&buffer, w as usize * 4, 125, 667)
    );
}

#[test]
fn page_cache_is_bounded_and_configurable() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    assert_eq!(doc.page_cache_capacity(), 4);
    doc.set_page_cache_capacity(1);
    for _ in 0..3 {
        for page in 0..3 {
            assert!(doc.char_count(page).unwrap() > 0);
        }
    }
    doc.set_page_cache_capacity(0);
    assert!(doc.page_text(2).unwrap().contains("third"));
    doc.clear_page_cache();
}

#[test]
fn background_search_interleaves_with_rendering() {
    struct Shared<'a>(pdf_core::document::PdfNativeDocument<'a>);
    unsafe impl Sync for Shared<'_> {}

    let bytes = large_fixture(200, 64);
    let doc = Shared({
        let _g = pdfium_guard();
        pdf().load_from_vec(bytes, None).unwrap()
    });
    let query = PdfNativeSearchQuery::new("needle", Default::default()).unwrap();
    let cancel = AtomicBool::new(false);
    let rendered = std::sync::atomic::AtomicU32::new(0);

    std::thread::scope(|scope| {
        let doc = &doc;
        let search = scope.spawn(|| doc.0.search(&query, 0, Some(&cancel), |_| true));
        let mut tile = vec![0u8; 64 * 64 * 4];
        while !search.is_finished() || rendered.load(Ordering::Relaxed) < 3 {
            let _g = pdfium_guard();
            doc.0
                .render_tile(0, 1., 0, 0, 64, 64, 256, &Default::default(), &mut tile)
                .unwrap();
            rendered.fetch_add(1, Ordering::Relaxed);
        }
        let summary = search.join().unwrap();
        assert_eq!(summary.pages_searched, 200);
        assert_eq!(summary.total_matches, 20);
    });
    assert!(rendered.load(Ordering::Relaxed) >= 3);
    let _g = pdfium_guard();
    drop(doc);
}

#[test]
fn streamed_document_searches_renders_and_saves_across_threads() {
    struct Shared<'a>(pdf_core::document::PdfNativeDocument<'a>);
    unsafe impl Sync for Shared<'_> {}

    let path = temp_path("streamed-threads.pdf");
    std::fs::write(&path, large_fixture(300, 64)).unwrap();
    let doc = Shared({
        let _g = pdfium_guard();
        pdf().load_from_path(path.to_str().unwrap(), None).unwrap()
    });
    let query = PdfNativeSearchQuery::new("needle", Default::default()).unwrap();
    let started = std::time::Instant::now();

    std::thread::scope(|scope| {
        let doc = &doc;
        let search = scope.spawn(|| doc.0.search(&query, 0, None, |_| true));
        let saver = scope.spawn(|| {
            let mut sizes = Vec::new();
            for _ in 0..3 {
                let _g = pdfium_guard();
                sizes.push(doc.0.save(&Default::default()).unwrap().len());
            }
            sizes
        });
        let mut tile = vec![0u8; 64 * 64 * 4];
        for page in 0..60 {
            let _g = pdfium_guard();
            doc.0
                .render_tile(page % 300, 1., 0, 0, 64, 64, 256, &Default::default(), &mut tile)
                .unwrap();
        }
        assert_eq!(search.join().unwrap().total_matches, 30);
        assert!(saver.join().unwrap().iter().all(|&n| n > 10_000));
    });
    assert!(started.elapsed() < std::time::Duration::from_secs(30));
    let _g = pdfium_guard();
    drop(doc);
    let _ = std::fs::remove_file(path);
}

#[test]
fn annotations_and_forms_render_independently() {
    let _g = pdfium_guard();
    let doc = pdf().load_from_vec(form_fixture(), None).unwrap();
    let (width, height) = (612u32, 792u32);
    let stride = width as usize * 4;
    let mut buffer = vec![0u8; stride * height as usize];
    let mut render = |annotations: bool, forms: bool| {
        let options = PdfNativeRenderOptions { annotations, forms, ..PdfNativeRenderOptions::default() };
        doc.render_tile(0, 1., 0, 0, width, height, stride, &options, &mut buffer).unwrap();
        (pixel(&buffer, stride, 200, 167), pixel(&buffer, stride, 150, 342))
    };
    let white = [255, 255, 255, 255];
    let green = [0, 255, 0, 255];
    let blue = [0, 0, 255, 255];
    assert_eq!(render(false, false), (white, white));
    assert_eq!(render(true, false), (white, blue));
    assert_eq!(render(false, true), (green, white));
    assert_eq!(render(true, true), (green, blue));
}
