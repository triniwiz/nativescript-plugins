mod common;

use common::*;
use pdf_core::interop::{outline_from_depths, pack_page_matches, PdfNativeViewDestination};
use pdf_core::pdfium_guard;
use pdf_core::types::*;
use pdf_core::viewer::PdfNativeSearchQuery;

#[test]
fn destinations_convert_to_and_from_view_space() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    let view = doc.destination_to_view(&PdfNativeDestination {
        page_index: 2,
        x: Some(15.),
        y: Some(700.),
        zoom: Some(2.),
    });
    assert_eq!(
        view,
        PdfNativeViewDestination { page_index: 2, x: Some(15.), y: Some(92.), zoom: Some(2.) }
    );
    assert_eq!(
        doc.destination_from_view(&view),
        PdfNativeDestination { page_index: 2, x: Some(15.), y: Some(700.), zoom: Some(2.) }
    );

    // A FitH top on a page rotated by 90 degrees lands on the view x axis.
    let rotated = doc.destination_to_view(&PdfNativeDestination {
        page_index: 1,
        x: None,
        y: Some(500.),
        zoom: None,
    });
    assert_eq!(rotated.x, Some(480.));
    assert_eq!(rotated.y, None);
    assert_eq!(doc.destination_from_view(&rotated).y, Some(500.));

    let missing = doc.destination_to_view(&PdfNativeDestination { page_index: 9, x: Some(1.), y: Some(1.), zoom: None });
    assert_eq!((missing.x, missing.y), (None, None));
}

#[test]
fn links_outline_and_metadata_json() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();

    assert_eq!(
        doc.links_json(0).unwrap(),
        r#"[{"page":1,"rect":{"x":72,"y":172,"width":128,"height":20},"url":"https://example.com/"},{"page":1,"rect":{"x":72,"y":222,"width":128,"height":20},"destination":{"page":3,"x":15,"y":92,"zoom":2}}]"#
    );
    assert_eq!(doc.links_json(2).unwrap(), "[]");
    assert!(doc.link_at_point_json(0, 400., 400.).unwrap().is_none());
    assert!(doc.link_at_point_json(0, 100., 180.).unwrap().unwrap().contains("example.com"));

    assert_eq!(
        doc.outline_json(),
        r#"[{"title":"Chapter 1","open":true,"destination":{"page":1,"x":0,"y":92},"children":[{"title":"Section 1.1","open":false,"destination":{"page":2,"x":480}}]},{"title":"Châpître 2","open":false,"url":"https://example.com/ch2"},{"title":"Chapter 3","open":false,"destination":{"page":3}}]"#
    );

    assert_eq!(
        doc.metadata_json(),
        r#"{"title":"Fixture Title","subject":"Subject line","author":"Tester","keywords":"a, b","creator":"raw writer","producer":"tests","creationDate":"2024-01-02T03:04:05+05:30","modificationDate":"2024-02-03T04:05:06Z"}"#
    );
}

#[test]
fn outline_tree_from_depths() {
    let item = |title: &str| PdfNativeOutlineItem::new(title, PdfNativeDestination::page(0));
    let tree = outline_from_depths([
        (0, item("a")),
        (1, item("a.1")),
        (2, item("a.1.1")),
        (1, item("a.2")),
        (0, item("b")),
        (3, item("b.x")),
    ]);
    assert_eq!(tree.len(), 2);
    assert_eq!(tree[0].children.len(), 2);
    assert_eq!(tree[0].children[0].children[0].title, "a.1.1");
    assert_eq!(tree[0].children[1].title, "a.2");
    assert_eq!(tree[1].children[0].title, "b.x");
}

#[test]
fn packed_search_matches() {
    let _g = pdfium_guard();
    let bytes = rich_fixture();
    let doc = pdf().load_from_slice(&bytes, None).unwrap();
    let query = PdfNativeSearchQuery::new("needle", Default::default()).unwrap();
    let mut matches = PdfNativePageMatches::default();
    doc.search_page(0, &query, &mut matches).unwrap();

    let mut packed = vec![-1.];
    let written = pack_page_matches(&matches, &mut packed);
    assert_eq!(written, packed.len() - 1);
    assert_eq!(written, matches.len() * 3 + matches.rects.len() * 4);
    assert_eq!(packed[1] as u32, matches.matches[0].start);
    assert_eq!(packed[2] as u32, matches.matches[0].count);
    assert_eq!(packed[3] as u32, matches.matches[0].rects_len);
    let rect = matches.rects[0];
    assert_eq!(&packed[4..8], &[rect.left, rect.top, rect.width(), rect.height()]);
}
