mod common;

use common::*;
use pdf_core::pdfium_guard;
use pdf_core::types::*;
use pdf_core::viewer::PdfNativeSearchQuery;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const PAGES: usize = 2000;
const FILLER: usize = 40 * 1024;

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024. * 1024.)
}

#[test]
fn two_thousand_pages_stream_from_disk() {
    let _g = pdfium_guard();
    let path = temp_path("large.pdf");
    {
        let bytes = large_fixture(PAGES, FILLER);
        std::fs::write(&path, &bytes).unwrap();
    }
    let file_size = std::fs::metadata(&path).unwrap().len();
    let pdf = pdf();

    let rss_before = rss_bytes().unwrap_or(0);
    let start = Instant::now();
    let doc = pdf.load_from_path(path.to_str().unwrap(), None).unwrap();
    let load_time = start.elapsed();
    let rss_loaded = rss_bytes().unwrap_or(0);
    assert_eq!(doc.page_count(), PAGES as u32);

    let start = Instant::now();
    let info = doc.pages_info();
    let sizes_time = start.elapsed();
    assert_eq!(info.len(), PAGES);
    assert!(info.iter().all(|p| p.width == 612. && p.height == 792.));

    let start = Instant::now();
    let mut tile = vec![0u8; 256 * 256 * 4];
    let (page_w, page_h) = doc.rendered_page_size(1000, 20.).unwrap();
    doc.render_tile(
        1000,
        20.,
        (72 * 20) as i32,
        ((792 - 712) * 20) as i32,
        256,
        256,
        1024,
        &Default::default(),
        &mut tile,
    )
    .unwrap();
    let tile_time = start.elapsed();
    assert!(
        tile.chunks_exact(4).any(|p| p[0] < 128),
        "tile at 20x zoom contains glyph ink"
    );

    let query = PdfNativeSearchQuery::new("needle", Default::default()).unwrap();
    let start = Instant::now();
    let mut first_result: Option<Duration> = None;
    let mut callbacks = 0usize;
    let mut pages_with_matches = 0usize;
    let summary = doc.search(&query, 0, None, |page| {
        callbacks += 1;
        if !page.is_empty() {
            pages_with_matches += 1;
            first_result.get_or_insert_with(|| start.elapsed());
            assert_eq!(page.page_index % 10, 0);
        }
        true
    });
    let search_time = start.elapsed();
    let rss_searched = rss_bytes().unwrap_or(0);
    assert_eq!(callbacks, PAGES);
    assert_eq!(pages_with_matches, PAGES / 10);
    assert_eq!(summary.total_matches as usize, PAGES / 10);
    let first_result = first_result.unwrap();
    assert!(
        first_result * 20 < search_time,
        "results stream before the search ends"
    );

    let cancel = AtomicBool::new(false);
    let mut seen = 0;
    let summary = doc.search(&query, 500, Some(&cancel), |_| {
        seen += 1;
        if seen == 50 {
            cancel.store(true, Ordering::Relaxed);
        }
        true
    });
    assert!(summary.cancelled);
    assert_eq!(summary.pages_searched, 50);

    let out = temp_path("large-out.pdf");
    let start = Instant::now();
    doc.save_to_path(&out, &Default::default()).unwrap();
    let save_time = start.elapsed();
    let out_size = std::fs::metadata(&out).unwrap().len();
    drop(doc);
    let rss_closed = rss_bytes().unwrap_or(0);

    let start = Instant::now();
    let bytes = std::fs::read(&path).unwrap();
    let in_memory = pdf.load_from_slice(&bytes, None).unwrap();
    let slice_load_time = start.elapsed();
    assert_eq!(in_memory.page_count(), PAGES as u32);
    drop(in_memory);

    println!(
        "large document: {PAGES} pages, {:.1} MB on disk\n  load_from_path {:?}, RSS +{:.1} MB\n  pages_info {:?}\n  20x tile of a {}x{} px page {:?}\n  search {:?} (first match after {:?}), RSS after search +{:.1} MB, after close +{:.1} MB\n  save_to_path {:?} ({:.1} MB)\n  load_from_slice {:?}",
        mb(file_size),
        load_time,
        mb(rss_loaded.saturating_sub(rss_before)),
        sizes_time,
        page_w,
        page_h,
        tile_time,
        search_time,
        first_result,
        mb(rss_searched.saturating_sub(rss_before)),
        mb(rss_closed.saturating_sub(rss_before)),
        save_time,
        mb(out_size),
        slice_load_time,
    );

    assert!(
        load_time < Duration::from_secs(2),
        "load took {load_time:?}"
    );
    assert!(
        sizes_time < Duration::from_secs(2),
        "pages_info took {sizes_time:?}"
    );
    if rss_before > 0 {
        assert!(
            rss_loaded.saturating_sub(rss_before) < file_size / 4,
            "loading from a path must not read the whole file into memory"
        );
    }

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(&out).unwrap();
}
