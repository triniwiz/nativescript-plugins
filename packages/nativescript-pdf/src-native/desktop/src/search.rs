use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use napi::bindgen_prelude::*;
use napi::threadsafe_function::ThreadsafeFunctionCallMode;
use pdf_core::types::{PdfNativePageMatches, PdfNativeSearchOptions};
use pdf_core::viewer::{PdfNativeSearch, PdfNativeSearchQuery};

use crate::document::{page_matches, NSCPdfPageMatches};
use napi::threadsafe_function::ThreadsafeFunction;
use crate::shared::DocCell;

const BATCH_INTERVAL: Duration = Duration::from_millis(32);

#[napi(object, object_from_js = false)]
pub struct NSCPdfSearchBatch {
    /// Every page searched since the previous batch, in search order.
    pub results: Vec<NSCPdfPageMatches>,
    pub pages_searched: u32,
    pub page_count: u32,
    pub total_matches: u32,
    pub done: bool,
    pub cancelled: bool,
}

pub struct SearchSummary {
    pub pages_searched: u32,
    pub total_matches: u32,
    pub cancelled: bool,
}

/// Searches one page per PDFium guard acquisition so renders interleave. `on_page` runs for
/// every page with the running totals; it returns `false` to stop.
pub fn run(
    doc: &DocCell,
    query: PdfNativeSearchQuery,
    start_page: u32,
    cancel: &AtomicBool,
    mut on_page: impl FnMut(&PdfNativePageMatches, &PdfNativeSearch) -> bool,
) -> SearchSummary {
    let count = doc.read(|d| d.page_count()).unwrap_or(0);
    let mut search = PdfNativeSearch::new(query, start_page, count);
    let mut results = PdfNativePageMatches::default();
    let mut cancelled = false;
    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let next = match doc.read(|d| search.next_page(d, &mut results)) {
            Ok(next) => next,
            Err(_) => {
                cancelled = true;
                break;
            }
        };
        if next.is_none() {
            break;
        }
        if !on_page(&results, &search) {
            cancelled = !search.is_finished();
            break;
        }
    }
    SearchSummary { pages_searched: search.pages_searched(), total_matches: search.total_matches(), cancelled }
}

#[napi(js_name = "NSCPdfSearch")]
pub struct NSCPdfSearch {
    cancel: Arc<AtomicBool>,
}

#[napi]
impl NSCPdfSearch {
    #[napi]
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn start(
    doc: Arc<DocCell>,
    query: &str,
    options: PdfNativeSearchOptions,
    start_page: u32,
    on_progress: Function<'_, NSCPdfSearchBatch, Unknown<'static>>,
) -> Result<NSCPdfSearch> {
    let tsfn: ThreadsafeFunction<NSCPdfSearchBatch, Unknown<'static>, NSCPdfSearchBatch, Status, false> =
        on_progress.build_threadsafe_function().callee_handled::<false>().build()?;
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    let query = PdfNativeSearchQuery::new(query, options);
    std::thread::Builder::new()
        .name("nsc-pdf-search".into())
        .spawn(move || {
            let doc = doc.isolated().unwrap_or(doc);
            let page_count = doc.read(|d| d.page_count()).unwrap_or(0);
            let Some(query) = query else {
                let batch = NSCPdfSearchBatch {
                    results: Vec::new(),
                    pages_searched: 0,
                    page_count,
                    total_matches: 0,
                    done: true,
                    cancelled: false,
                };
                tsfn.call(batch, ThreadsafeFunctionCallMode::NonBlocking);
                return;
            };
            let mut pending = Vec::new();
            let mut last = Instant::now();
            let summary = run(&doc, query, start_page, &flag, |page, search| {
                pending.push(page_matches(page));
                if last.elapsed() >= BATCH_INTERVAL && !search.is_finished() {
                    last = Instant::now();
                    let batch = NSCPdfSearchBatch {
                        results: std::mem::take(&mut pending),
                        pages_searched: search.pages_searched(),
                        page_count: search.page_count(),
                        total_matches: search.total_matches(),
                        done: false,
                        cancelled: false,
                    };
                    tsfn.call(batch, ThreadsafeFunctionCallMode::NonBlocking);
                }
                true
            });
            let batch = NSCPdfSearchBatch {
                results: pending,
                pages_searched: summary.pages_searched,
                page_count,
                total_matches: summary.total_matches,
                done: true,
                cancelled: summary.cancelled,
            };
            tsfn.call(batch, ThreadsafeFunctionCallMode::NonBlocking);
        })
        .map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(NSCPdfSearch { cancel })
}
