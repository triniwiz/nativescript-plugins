mod common;

use common::*;
use pdf_core::document::{
    PdfNativeDocument, PdfNativeDocumentConfig, PdfNativeStyle, PdfNativeTextOptions,
};
use pdf_core::pdfium_guard;
use pdf_core::table::{PdfTable, TableCellOrString};
use pdf_core::types::*;
use pdfium_render::prelude::PdfiumError;

fn texts(doc: &PdfNativeDocument) -> Vec<String> {
    (0..doc.page_count())
        .map(|i| doc.page_text(i).unwrap())
        .collect()
}

fn reload(bytes: &[u8]) -> PdfNativeDocument<'static> {
    pdf().load_from_vec(bytes.to_vec(), None).unwrap()
}

#[test]
fn drawing_ops_apply_to_existing_pages() {
    let _g = pdfium_guard();
    let mut doc = pdf().load_from_vec(rich_fixture(), None).unwrap();

    let options = PdfNativeRenderOptions::default();
    let mut before = vec![0u8; 100 * 100 * 4];
    doc.render_tile(2, 1., 50, 50, 100, 100, 400, &options, &mut before)
        .unwrap();
    assert!(!doc.page_text(2).unwrap().contains("Added"));

    doc.set_page(2);
    doc.set_font("times", "normal", "normal");
    doc.add_text("Added text", 20., 20., PdfNativeTextOptions::default())
        .unwrap();
    doc.set_fill_color(0, 0, 255, 255);
    doc.rect(20., 30., 30., 30., PdfNativeStyle::F).unwrap();
    doc.circle(100., 100., 10., PdfNativeStyle::S).unwrap();
    doc.add_image_raw(
        &[0, 255, 0, 255].repeat(4),
        2,
        2,
        150.,
        20.,
        Some(10.),
        Some(10.),
    )
    .unwrap();
    let table = PdfTable {
        head: vec![vec![
            TableCellOrString::from("Name"),
            TableCellOrString::from("Qty"),
        ]],
        body: vec![vec![
            TableCellOrString::from("Widget"),
            TableCellOrString::from("42"),
        ]],
        ..Default::default()
    };
    doc.table(&table).unwrap();

    let text = doc.page_text(2).unwrap();
    assert!(text.contains("Added text"), "{text:?}");
    assert!(text.contains("Widget"));
    let mut after = vec![0u8; 100 * 100 * 4];
    doc.render_tile(2, 1., 50, 50, 100, 100, 400, &options, &mut after)
        .unwrap();
    assert_ne!(before, after, "cached page was invalidated after drawing");

    let saved = reload(&doc.save_to_bytes().unwrap());
    let text = saved.page_text(2).unwrap();
    assert!(text.contains("third page") && text.contains("Added text") && text.contains("42"));
    assert!(saved.page_text(0).unwrap().starts_with("Hello"));
}

#[test]
fn page_structure_operations() {
    let _g = pdfium_guard();
    let mut doc = pdf().load_from_vec(rich_fixture(), None).unwrap();

    doc.insert_blank_page(1, 300., 400.).unwrap();
    assert_eq!(doc.page_count(), 4);
    assert_eq!(doc.current_page(), 1);
    assert_eq!(
        doc.page_size(1),
        Some(PdfNativeSize {
            width: 300.,
            height: 400.
        })
    );
    doc.set_page_rotation(1, PdfNativePageRotation::Cw90)
        .unwrap();
    assert_eq!(
        doc.page_size(1),
        Some(PdfNativeSize {
            width: 400.,
            height: 300.
        })
    );
    assert_eq!(doc.page_rotation(1).unwrap(), PdfNativePageRotation::Cw90);
    doc.remove_page(1).unwrap();
    assert_eq!(doc.page_count(), 3);

    doc.move_pages(&[2], 0).unwrap();
    let t = texts(&doc);
    assert!(t[0].contains("third") && t[1].starts_with("Hello") && t[2].contains("Rotated"));

    doc.reorder_pages(&[1, 2, 0]).unwrap();
    let t = texts(&doc);
    assert!(t[0].starts_with("Hello") && t[1].contains("Rotated") && t[2].contains("third"));

    assert!(matches!(
        doc.move_pages(&[5], 0),
        Err(PdfiumError::PageIndexOutOfBounds)
    ));
    assert!(doc.reorder_pages(&[0, 0, 1]).is_err());
    assert!(doc.reorder_pages(&[0, 1]).is_err());
    assert!(doc.remove_page(3).is_err());

    doc.insert_blank_page(99, 100., 100.).unwrap();
    assert_eq!(doc.page_count(), 4);
    assert_eq!(
        doc.page_size(3),
        Some(PdfNativeSize {
            width: 100.,
            height: 100.
        })
    );

    doc.set_page(3);
    doc.remove_pages(1, 10).unwrap();
    assert_eq!(doc.page_count(), 1);
    assert_eq!(doc.current_page(), 0);

    let saved = reload(&doc.save_to_bytes().unwrap());
    assert_eq!(saved.page_count(), 1);
    assert!(saved.page_text(0).unwrap().starts_with("Hello"));
}

#[test]
fn merge_and_split() {
    let _g = pdfium_guard();
    let source = pdf().load_from_vec(rich_fixture(), None).unwrap();

    let mut merged = pdf().create_empty_document().unwrap();
    assert_eq!(merged.page_count(), 0);
    merged.append_document(&source).unwrap();
    merged.append_document(&source).unwrap();
    assert_eq!(merged.page_count(), 6);
    merged.import_page_range(&source, 2, 1, 0).unwrap();
    assert!(merged.page_text(0).unwrap().contains("third"));
    merged.import_pages(&source, Some(&[1]), 99).unwrap();
    assert_eq!(merged.page_count(), 8);
    assert!(merged.page_text(7).unwrap().contains("Rotated"));
    assert_eq!(
        merged.page_size(7),
        Some(PdfNativeSize {
            width: 752.,
            height: 592.
        })
    );
    assert!(merged.import_pages(&source, Some(&[3]), 0).is_err());
    assert!(merged.import_page_range(&source, 3, 1, 0).is_err());

    let saved = reload(&merged.save_to_bytes().unwrap());
    assert_eq!(saved.page_count(), 8);

    let extracted = source.extract_pages(&[2, 0]).unwrap();
    assert_eq!(extracted.page_count(), 2);
    let t = texts(&extracted);
    assert!(t[0].contains("third") && t[1].starts_with("Hello"));
    let range = source.extract_page_range(1, 5).unwrap();
    assert_eq!(range.page_count(), 2);
    assert!(source.extract_page_range(3, 1).is_err());

    let saved = reload(&range.save_to_bytes().unwrap());
    assert!(saved.page_text(0).unwrap().contains("Rotated"));
    assert_eq!(source.page_count(), 3);
}

#[test]
fn uri_links_on_new_documents() {
    let _g = pdfium_guard();
    let mut doc = PdfNativeDocument::new(pdf(), PdfNativeDocumentConfig::default()).unwrap();
    let rect = PdfNativeRect::new(50., 60., 150., 80.);
    doc.add_uri_link(0, &rect, "https://a.example/path?q=1")
        .unwrap();
    assert!(doc.add_uri_link(4, &rect, "https://a.example/").is_err());

    let mut links = Vec::new();
    doc.page_links(0, &mut links).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].rect, rect);

    let saved = reload(&doc.save_to_bytes().unwrap());
    saved.page_links(0, &mut links).unwrap();
    assert_eq!(
        links[0].target,
        PdfNativeLinkTarget::Uri("https://a.example/path?q=1".into())
    );
    assert_eq!(links[0].rect, rect);
}

#[cfg(feature = "postprocess")]
#[test]
fn internal_links_resolve_at_save_time() {
    let _g = pdfium_guard();
    let mut doc = PdfNativeDocument::new(pdf(), PdfNativeDocumentConfig::default()).unwrap();
    doc.add_page(None, None).unwrap();
    doc.add_page(None, None).unwrap();
    let a = PdfNativeRect::new(50., 100., 150., 120.);
    let b = PdfNativeRect::new(50., 200., 150., 220.);
    let destination = PdfNativeDestination {
        page_index: 2,
        x: Some(10.),
        y: Some(500.),
        zoom: Some(1.5),
    };
    doc.add_page_link(0, &a, destination).unwrap();
    doc.add_page_link(1, &b, PdfNativeDestination::page(0))
        .unwrap();
    doc.add_uri_link(1, &a, "https://b.example/").unwrap();

    let bytes = doc.save_to_bytes().unwrap();
    let saved = reload(&bytes);
    let mut links = Vec::new();
    saved.page_links(0, &mut links).unwrap();
    assert_eq!(
        links,
        vec![PdfNativeLink {
            rect: a,
            target: PdfNativeLinkTarget::Destination(destination)
        }]
    );
    saved.page_links(1, &mut links).unwrap();
    assert_eq!(links.len(), 2);
    assert_eq!(
        links[0].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination::page(0))
    );
    assert_eq!(
        links[1].target,
        PdfNativeLinkTarget::Uri("https://b.example/".into())
    );

    // Saving twice gives the same links; the marker is never visible in the output.
    let again = reload(&doc.save_to_bytes().unwrap());
    again.page_links(0, &mut links).unwrap();
    assert_eq!(
        links[0].target,
        PdfNativeLinkTarget::Destination(destination)
    );
    assert!(!bytes.windows(9).any(|w| w == b"nsc-goto-"));
}

#[cfg(feature = "postprocess")]
#[test]
fn outline_and_metadata_writing() {
    let _g = pdfium_guard();
    let mut doc = pdf().load_from_vec(rich_fixture(), None).unwrap();
    let outline = vec![
        PdfNativeOutlineItem {
            open: true,
            ..PdfNativeOutlineItem::new(
                "Intro ✓",
                PdfNativeDestination {
                    page_index: 0,
                    x: Some(0.),
                    y: Some(792.),
                    zoom: None,
                },
            )
        }
        .with_children(vec![
            PdfNativeOutlineItem::new("Résumé", PdfNativeDestination::page(1)),
            PdfNativeOutlineItem {
                title: "Docs".into(),
                target: PdfNativeLinkTarget::Uri("https://docs.example/".into()),
                children: vec![PdfNativeOutlineItem::new(
                    "Deep",
                    PdfNativeDestination::page(2),
                )],
                open: false,
            },
        ]),
        PdfNativeOutlineItem::new(
            "End",
            PdfNativeDestination {
                page_index: 2,
                x: None,
                y: Some(100.),
                zoom: Some(3.),
            },
        ),
    ];
    doc.set_outline(outline.clone()).unwrap();
    doc.set_metadata(&PdfNativeMetadata {
        title: Some("Résumé ✓ 日本".into()),
        author: Some("Ada".into()),
        ..Default::default()
    })
    .unwrap();
    doc.set_metadata_value(PdfNativeMetadataKey::Keywords, None)
        .unwrap();
    assert_eq!(doc.metadata().title.as_deref(), Some("Résumé ✓ 日本"));
    assert_eq!(doc.metadata().keywords, None);

    let saved = reload(&doc.save_to_bytes().unwrap());
    let read = saved.outline();
    assert_eq!(read.len(), 2);
    assert_eq!(read[0].title, "Intro ✓");
    assert!(read[0].open);
    assert_eq!(read[0].target, outline[0].target);
    assert_eq!(read[0].children.len(), 2);
    assert_eq!(read[0].children[0].title, "Résumé");
    assert_eq!(read[0].children[1].target, outline[0].children[1].target);
    assert!(!read[0].children[1].open);
    assert_eq!(read[0].children[1].children[0].title, "Deep");
    assert_eq!(read[1].target, outline[1].target);

    let metadata = saved.metadata();
    assert_eq!(metadata.title.as_deref(), Some("Résumé ✓ 日本"));
    assert_eq!(metadata.author.as_deref(), Some("Ada"));
    assert_eq!(metadata.keywords, None);
    assert_eq!(metadata.subject.as_deref(), Some("Subject line"));
    assert_eq!(saved.page_count(), 3);
    assert!(saved.page_text(0).unwrap().starts_with("Hello"));

    doc.set_outline(Vec::new()).unwrap();
    assert!(reload(&doc.save_to_bytes().unwrap()).outline().is_empty());
}

#[cfg(feature = "postprocess")]
#[test]
fn metadata_and_outline_on_created_documents() {
    let _g = pdfium_guard();
    let mut doc = PdfNativeDocument::new(pdf(), PdfNativeDocumentConfig::default()).unwrap();
    doc.add_text("Created", 20., 20., PdfNativeTextOptions::default())
        .unwrap();
    doc.add_page(None, None).unwrap();
    doc.set_metadata(&PdfNativeMetadata {
        title: Some("New".into()),
        author: Some("Writer".into()),
        subject: Some("S".into()),
        keywords: Some("k1 k2".into()),
        creator: Some("pdf-core".into()),
        creation_date: Some(
            PdfNativeDate {
                year: 2026,
                month: 12,
                day: 17,
                ..Default::default()
            }
            .to_pdf_string(),
        ),
        ..Default::default()
    })
    .unwrap();
    doc.set_outline(vec![PdfNativeOutlineItem::new(
        "Page 2",
        PdfNativeDestination::page(1),
    )])
    .unwrap();

    let path = temp_path("created.pdf");
    doc.save_to_path(&path, &Default::default()).unwrap();
    let saved = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
    let metadata = saved.metadata();
    assert_eq!(metadata.title.as_deref(), Some("New"));
    assert_eq!(metadata.creator.as_deref(), Some("pdf-core"));
    assert_eq!(metadata.creation_date.as_deref(), Some("D:20261217000000Z"));
    assert_eq!(
        saved.outline()[0].target,
        PdfNativeLinkTarget::Destination(PdfNativeDestination::page(1))
    );
    assert!(saved.page_text(0).unwrap().contains("Created"));
    drop(saved);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn save_variants() {
    let _g = pdfium_guard();
    let original = rich_fixture();
    let doc = pdf().load_from_slice(&original, None).unwrap();

    let bytes = doc.save(&Default::default()).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert_eq!(reload(&bytes).page_count(), 3);

    let versioned = doc
        .save(&PdfNativeSaveOptions {
            version: Some(17),
            ..Default::default()
        })
        .unwrap();
    assert!(versioned.starts_with(b"%PDF-1.7"));

    let incremental = doc
        .save(&PdfNativeSaveOptions {
            incremental: true,
            ..Default::default()
        })
        .unwrap();
    assert!(
        incremental.starts_with(&original),
        "incremental output keeps the original bytes"
    );

    let path = temp_path("save.pdf");
    doc.save_to_path(&path, &Default::default()).unwrap();
    assert_eq!(reload(&std::fs::read(&path).unwrap()).page_count(), 3);
    assert!(
        doc.save_to_path(
            std::env::temp_dir().join("missing-dir/x/y.pdf"),
            &Default::default()
        )
        .is_err()
    );
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn save_over_streamed_source() {
    let _g = pdfium_guard();
    let path = temp_path("overwrite.pdf");
    std::fs::write(&path, rich_fixture()).unwrap();
    let mut doc = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
    doc.set_page(0);
    doc.add_text("Overwritten", 20., 250., PdfNativeTextOptions::default())
        .unwrap();
    doc.save_to_path(&path, &Default::default()).unwrap();
    // The open document still reads the original file through its handle.
    assert!(doc.page_text(2).unwrap().contains("third"));
    drop(doc);

    let saved = pdf().load_from_path(path.to_str().unwrap(), None).unwrap();
    assert!(saved.page_text(0).unwrap().contains("Overwritten"));
    assert_eq!(saved.page_count(), 3);
    drop(saved);
    std::fs::remove_file(path).unwrap();
}

#[cfg(feature = "postprocess")]
#[test]
fn incremental_save_with_metadata_keeps_original_bytes() {
    let _g = pdfium_guard();
    let original = rich_fixture();
    let mut doc = pdf().load_from_slice(&original, None).unwrap();
    doc.set_metadata_value(PdfNativeMetadataKey::Title, Some("Updated"))
        .unwrap();
    let out = doc
        .save(&PdfNativeSaveOptions {
            incremental: true,
            ..Default::default()
        })
        .unwrap();
    assert!(out.starts_with(&original));
    assert!(
        out.len() < original.len() + 2048,
        "only the delta is appended"
    );
    let saved = reload(&out);
    assert_eq!(saved.metadata().title.as_deref(), Some("Updated"));
    assert_eq!(saved.metadata().author.as_deref(), Some("Tester"));
}

#[cfg(feature = "postprocess")]
#[test]
fn encryption_algorithms_and_permissions() {
    let _g = pdfium_guard();
    let source = pdf().load_from_vec(rich_fixture(), None).unwrap();
    for (algorithm, revision) in [
        (PdfNativeEncryptionAlgorithm::Rc4_128, 3),
        (PdfNativeEncryptionAlgorithm::Aes128, 4),
        (PdfNativeEncryptionAlgorithm::Aes256, 6),
    ] {
        let options = PdfNativeSaveOptions {
            encryption: Some(PdfNativeEncryption {
                user_password: "user".into(),
                owner_password: "owner".into(),
                permissions: permissions::PRINT | permissions::COPY,
                algorithm,
                encrypt_metadata: true,
            }),
            ..Default::default()
        };
        let bytes = source.save(&options).unwrap();
        assert!(
            !bytes.windows(6).any(|w| w == b"needle"),
            "{algorithm:?} leaves plaintext"
        );

        assert!(matches!(
            pdf().load_from_vec(bytes.clone(), None),
            Err(PdfiumError::PdfiumLibraryInternalError(_))
        ));
        assert!(pdf().load_from_vec(bytes.clone(), Some("wrong")).is_err());

        let user = pdf().load_from_vec(bytes.clone(), Some("user")).unwrap();
        assert_eq!(
            user.security_handler_revision(),
            Some(revision),
            "{algorithm:?}"
        );
        assert!(user.page_text(0).unwrap().starts_with("Hello"));
        assert_eq!(user.metadata().title.as_deref(), Some("Fixture Title"));
        let p = user.permissions();
        assert!(p & permissions::PRINT != 0 && p & permissions::COPY != 0);
        assert!(
            p & permissions::MODIFY == 0,
            "{algorithm:?} permissions {p:#x}"
        );
        assert_eq!(user.outline().len(), 3);

        let owner = pdf().load_from_vec(bytes.clone(), Some("owner")).unwrap();
        assert_eq!(owner.page_count(), 3);
    }

    let open = PdfNativeSaveOptions {
        encryption: Some(PdfNativeEncryption {
            owner_password: "owner".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let bytes = source.save(&open).unwrap();
    let doc = pdf().load_from_vec(bytes, None).unwrap();
    assert!(doc.is_encrypted());
    assert_eq!(doc.page_count(), 3);
}

#[cfg(feature = "postprocess")]
#[test]
fn encrypted_sources_keep_or_drop_security() {
    let _g = pdfium_guard();
    let source = pdf().load_from_vec(rich_fixture(), None).unwrap();
    let encrypted = source
        .save(&PdfNativeSaveOptions {
            encryption: Some(PdfNativeEncryption {
                user_password: "pw".into(),
                algorithm: PdfNativeEncryptionAlgorithm::Aes128,
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();

    let mut doc = pdf().load_from_vec(encrypted.clone(), Some("pw")).unwrap();
    doc.set_metadata_value(PdfNativeMetadataKey::Title, Some("Still secret"))
        .unwrap();
    let kept = doc.save(&Default::default()).unwrap();
    assert!(pdf().load_from_vec(kept.clone(), None).is_err());
    let reopened = pdf().load_from_vec(kept, Some("pw")).unwrap();
    assert_eq!(reopened.metadata().title.as_deref(), Some("Still secret"));
    assert!(reopened.page_text(0).unwrap().starts_with("Hello"));

    let plain = doc
        .save(&PdfNativeSaveOptions {
            remove_security: true,
            ..Default::default()
        })
        .unwrap();
    let reopened = pdf().load_from_vec(plain, None).unwrap();
    assert!(!reopened.is_encrypted());
    assert_eq!(reopened.metadata().title.as_deref(), Some("Still secret"));

    let reencrypted = doc
        .save(&PdfNativeSaveOptions {
            encryption: Some(PdfNativeEncryption {
                user_password: "new".into(),
                ..Default::default()
            }),
            ..Default::default()
        })
        .unwrap();
    assert!(
        pdf()
            .load_from_vec(reencrypted.clone(), Some("pw"))
            .is_err()
    );
    assert_eq!(
        pdf()
            .load_from_vec(reencrypted, Some("new"))
            .unwrap()
            .security_handler_revision(),
        Some(6)
    );
}

#[cfg(not(feature = "postprocess"))]
#[test]
fn postprocess_features_report_unsupported() {
    let _g = pdfium_guard();
    let mut doc = PdfNativeDocument::new(pdf(), PdfNativeDocumentConfig::default()).unwrap();
    let rect = PdfNativeRect::new(0., 0., 10., 10.);
    assert!(
        doc.add_page_link(0, &rect, PdfNativeDestination::page(0))
            .is_err()
    );
    assert!(doc.set_outline(Vec::new()).is_err());
    assert!(
        doc.set_metadata_value(PdfNativeMetadataKey::Title, Some("x"))
            .is_err()
    );
    let options = PdfNativeSaveOptions {
        encryption: Some(Default::default()),
        ..Default::default()
    };
    assert!(doc.save(&options).is_err());
    assert!(doc.save(&Default::default()).is_ok());
}
