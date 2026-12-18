use crate::edit::{PendingEdits, PendingGoTo};
use crate::types::*;
use lopdf::encryption::crypt_filters::{Aes128CryptFilter, Aes256CryptFilter, CryptFilter};
use lopdf::{
    Dictionary, Document, EncryptionState, EncryptionVersion, IncrementalDocument, LoadOptions,
    Object, ObjectId, Permissions, StringFormat, text_string,
};
use pdfium_render::prelude::PdfiumError;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Display;
use std::io::{self, Write};
use std::sync::Arc;

const MAX_OUTLINE_DEPTH: usize = 64;

fn error(e: impl Display) -> PdfiumError {
    PdfiumError::IoError(io::Error::other(e.to_string()))
}

/// Incremental updates keep PDFium's output byte for byte; they are used when the caller asks
/// for one and to keep a still-encrypted source's security handler. Everything else, including
/// encryption, is a full rewrite so no stale revision remains in the file.
enum Target {
    Full(Document),
    Incremental(IncrementalDocument),
}

impl Target {
    fn prev(&self) -> &Document {
        match self {
            Target::Full(doc) => doc,
            Target::Incremental(doc) => doc.get_prev_documents(),
        }
    }

    fn get(&self, id: ObjectId) -> Option<&Object> {
        match self {
            Target::Full(doc) => doc.objects.get(&id),
            Target::Incremental(doc) => doc
                .new_document
                .objects
                .get(&id)
                .or_else(|| doc.get_prev_documents().objects.get(&id)),
        }
    }

    fn get_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        match self {
            Target::Full(doc) => doc.objects.get_mut(&id),
            Target::Incremental(doc) => {
                doc.opt_clone_object_to_new_document(id).ok()?;
                doc.new_document.objects.get_mut(&id)
            }
        }
    }

    fn reserve(&mut self) -> ObjectId {
        match self {
            Target::Full(doc) => doc.new_object_id(),
            Target::Incremental(doc) => doc.new_document.new_object_id(),
        }
    }

    fn set(&mut self, id: ObjectId, object: Object) {
        match self {
            Target::Full(doc) => doc.objects.insert(id, object),
            Target::Incremental(doc) => doc.new_document.objects.insert(id, object),
        };
    }

    fn add(&mut self, object: Object) -> ObjectId {
        let id = self.reserve();
        self.set(id, object);
        id
    }

    fn trailer(&self) -> &Dictionary {
        match self {
            Target::Full(doc) => &doc.trailer,
            Target::Incremental(doc) => &doc.new_document.trailer,
        }
    }

    fn trailer_mut(&mut self) -> &mut Dictionary {
        match self {
            Target::Full(doc) => &mut doc.trailer,
            Target::Incremental(doc) => &mut doc.new_document.trailer,
        }
    }

    fn catalog_id(&self) -> Result<ObjectId, PdfiumError> {
        self.trailer()
            .get(b"Root")
            .and_then(Object::as_reference)
            .map_err(error)
    }

    fn dict_mut(&mut self, id: ObjectId) -> Result<&mut Dictionary, PdfiumError> {
        self.get_mut(id)
            .ok_or_else(|| error("missing object"))?
            .as_dict_mut()
            .map_err(error)
    }
}

pub(crate) fn apply(
    bytes: Vec<u8>,
    password: Option<&str>,
    pending: &PendingEdits,
    options: &PdfNativeSaveOptions,
    writer: &mut dyn Write,
) -> Result<(), PdfiumError> {
    let load_options = match password {
        Some(password) => LoadOptions::with_password(password),
        None => LoadOptions::default(),
    };
    let document = Document::load_mem_with_options(&bytes, load_options).map_err(error)?;
    let incremental = options.encryption.is_none() && (options.incremental || password.is_some());
    let mut target = if incremental {
        Target::Incremental(IncrementalDocument::create_from(bytes, document))
    } else {
        drop(bytes);
        Target::Full(document)
    };

    let pages: Vec<ObjectId> = target.prev().get_pages().into_values().collect();

    apply_metadata(&mut target, &pending.metadata)?;
    if !pending.goto_links.is_empty() {
        apply_goto_links(&mut target, &pending.goto_links, &pages);
    }
    if let Some(outline) = pending.outline.as_ref() {
        apply_outline(&mut target, outline, &pages)?;
    }

    let mut writer = writer;
    match target {
        Target::Full(mut document) => {
            if let Some(encryption) = options.encryption.as_ref() {
                encrypt(&mut document, encryption)?;
            }
            document.save_to(&mut writer).map_err(error)
        }
        Target::Incremental(mut document) => {
            if document.new_document.objects.is_empty() {
                return writer
                    .write_all(document.get_prev_documents_bytes())
                    .map_err(PdfiumError::IoError);
            }
            document.save_to(&mut writer).map_err(error)
        }
    }
}

fn apply_metadata(
    target: &mut Target,
    metadata: &[Option<Option<String>>; 8],
) -> Result<(), PdfiumError> {
    if metadata.iter().all(Option::is_none) {
        return Ok(());
    }
    let existing = match target.trailer().get(b"Info") {
        Ok(Object::Reference(id)) if target.get(*id).is_some_and(|o| o.as_dict().is_ok()) => {
            Some(*id)
        }
        _ => None,
    };
    let info = match existing {
        Some(id) => id,
        None => {
            let inline = match target.trailer().get(b"Info") {
                Ok(Object::Dictionary(dict)) => dict.clone(),
                _ => Dictionary::new(),
            };
            let id = target.add(Object::Dictionary(inline));
            target.trailer_mut().set("Info", Object::Reference(id));
            id
        }
    };
    let dict = target.dict_mut(info)?;
    for key in PdfNativeMetadataKey::ALL {
        match &metadata[key as usize] {
            Some(Some(value)) => dict.set(key.pdf_key(), text_string(value)),
            Some(None) => {
                dict.remove(key.pdf_key().as_bytes());
            }
            None => {}
        }
    }
    Ok(())
}

fn destination_array(destination: &PdfNativeDestination, pages: &[ObjectId]) -> Option<Object> {
    let page = *pages.get(destination.page_index as usize)?;
    let number = |v: Option<f32>| v.map_or(Object::Null, |v| Object::Real(v as f64));
    let array = if destination.x.is_none() && destination.y.is_none() && destination.zoom.is_none()
    {
        vec![Object::Reference(page), Object::Name(b"Fit".to_vec())]
    } else {
        vec![
            Object::Reference(page),
            Object::Name(b"XYZ".to_vec()),
            number(destination.x),
            number(destination.y),
            number(destination.zoom),
        ]
    };
    Some(Object::Array(array))
}

enum AnnotsLocation {
    InPage(ObjectId),
    Array(ObjectId),
}

fn annots_array<'t>(
    target: &'t Target,
    page: ObjectId,
) -> Option<(AnnotsLocation, &'t Vec<Object>)> {
    let dict = target.get(page)?.as_dict().ok()?;
    match dict.get(b"Annots").ok()? {
        Object::Reference(id) => Some((
            AnnotsLocation::Array(*id),
            target.get(*id)?.as_array().ok()?,
        )),
        Object::Array(array) => Some((AnnotsLocation::InPage(page), array)),
        _ => None,
    }
}

fn annots_array_mut<'t>(
    target: &'t mut Target,
    location: &AnnotsLocation,
) -> Option<&'t mut Vec<Object>> {
    match location {
        AnnotsLocation::Array(id) => target.get_mut(*id)?.as_array_mut().ok(),
        AnnotsLocation::InPage(page) => target
            .get_mut(*page)?
            .as_dict_mut()
            .ok()?
            .get_mut(b"Annots")
            .ok()?
            .as_array_mut()
            .ok(),
    }
}

fn marker_of<'t>(target: &'t Target, entry: &'t Object) -> Option<&'t [u8]> {
    let dict = match entry {
        Object::Reference(id) => target.get(*id)?.as_dict().ok()?,
        Object::Dictionary(dict) => dict,
        _ => return None,
    };
    dict.get(b"NM").and_then(Object::as_str).ok()
}

fn resolve_link(dict: &mut Dictionary, array: Option<Object>) {
    dict.remove(b"NM");
    dict.remove(b"A");
    if let Some(array) = array {
        dict.set("Dest", array);
    }
}

/// PDFium writes new annotations inline in `/Annots`, existing ones stay indirect; both are handled.
fn apply_goto_links(target: &mut Target, links: &[PendingGoTo], pages: &[ObjectId]) {
    let mut remaining: HashMap<&[u8], &PdfNativeDestination> = links
        .iter()
        .map(|l| (l.marker.as_bytes(), &l.destination))
        .collect();
    for &page in pages {
        if remaining.is_empty() {
            break;
        }
        let Some((location, entries)) = annots_array(target, page) else {
            continue;
        };
        let mut found: Vec<(usize, Option<ObjectId>, Option<Object>)> = Vec::new();
        for (i, entry) in entries.iter().enumerate() {
            if let Some(destination) = marker_of(target, entry).and_then(|m| remaining.remove(m)) {
                found.push((
                    i,
                    entry.as_reference().ok(),
                    destination_array(destination, pages),
                ));
            }
        }
        for (i, reference, array) in found {
            match reference {
                Some(id) => {
                    if let Some(Ok(dict)) = target.get_mut(id).map(Object::as_dict_mut) {
                        resolve_link(dict, array);
                    }
                }
                None => {
                    if let Some(Ok(dict)) = annots_array_mut(target, &location)
                        .and_then(|entries| entries.get_mut(i))
                        .map(Object::as_dict_mut)
                    {
                        resolve_link(dict, array);
                    }
                }
            }
        }
    }
}

fn outline_action(
    target: &PdfNativeLinkTarget,
    pages: &[ObjectId],
) -> Option<(&'static str, Object)> {
    match target {
        PdfNativeLinkTarget::Destination(destination) => {
            destination_array(destination, pages).map(|d| ("Dest", d))
        }
        PdfNativeLinkTarget::Uri(uri) => {
            let mut action = Dictionary::new();
            action.set("S", Object::Name(b"URI".to_vec()));
            action.set(
                "URI",
                Object::String(uri.as_bytes().to_vec(), StringFormat::Literal),
            );
            Some(("A", Object::Dictionary(action)))
        }
        PdfNativeLinkTarget::External(Some(path)) => {
            let mut action = Dictionary::new();
            action.set("S", Object::Name(b"Launch".to_vec()));
            action.set("F", text_string(path));
            Some(("A", Object::Dictionary(action)))
        }
        _ => None,
    }
}

/// Returns (first, last, visible descendant count).
fn build_outline_level(
    target: &mut Target,
    items: &[PdfNativeOutlineItem],
    parent: ObjectId,
    pages: &[ObjectId],
    depth: usize,
) -> (ObjectId, ObjectId, i64) {
    let ids: Vec<ObjectId> = items.iter().map(|_| target.reserve()).collect();
    let mut visible = 0i64;
    for (i, item) in items.iter().enumerate() {
        let mut dict = Dictionary::new();
        dict.set("Title", text_string(&item.title));
        dict.set("Parent", Object::Reference(parent));
        if i > 0 {
            dict.set("Prev", Object::Reference(ids[i - 1]));
        }
        if i + 1 < ids.len() {
            dict.set("Next", Object::Reference(ids[i + 1]));
        }
        let mut child_visible = 0;
        if !item.children.is_empty() && depth < MAX_OUTLINE_DEPTH {
            let (first, last, count) =
                build_outline_level(target, &item.children, ids[i], pages, depth + 1);
            dict.set("First", Object::Reference(first));
            dict.set("Last", Object::Reference(last));
            dict.set(
                "Count",
                Object::Integer(if item.open { count } else { -count }),
            );
            child_visible = count;
        }
        if let Some((key, value)) = outline_action(&item.target, pages) {
            dict.set(key, value);
        }
        target.set(ids[i], Object::Dictionary(dict));
        visible += 1 + if item.open { child_visible } else { 0 };
    }
    (ids[0], ids[ids.len() - 1], visible)
}

fn apply_outline(
    target: &mut Target,
    items: &[PdfNativeOutlineItem],
    pages: &[ObjectId],
) -> Result<(), PdfiumError> {
    let catalog = target.catalog_id()?;
    if items.is_empty() {
        target.dict_mut(catalog)?.remove(b"Outlines");
        return Ok(());
    }
    let root = target.reserve();
    let (first, last, count) = build_outline_level(target, items, root, pages, 0);
    let mut dict = Dictionary::new();
    dict.set("Type", Object::Name(b"Outlines".to_vec()));
    dict.set("First", Object::Reference(first));
    dict.set("Last", Object::Reference(last));
    dict.set("Count", Object::Integer(count));
    target.set(root, Object::Dictionary(dict));
    target
        .dict_mut(catalog)?
        .set("Outlines", Object::Reference(root));
    Ok(())
}

fn random_bytes<const N: usize>() -> Result<[u8; N], PdfiumError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(error)?;
    Ok(bytes)
}

fn raise_version(document: &mut Document, minimum: &str) {
    let parse = |v: &str| {
        v.split_once('.')
            .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
    };
    if parse(&document.version) < parse(minimum) {
        document.version = minimum.to_string();
    }
}

fn encrypt(document: &mut Document, encryption: &PdfNativeEncryption) -> Result<(), PdfiumError> {
    if !document.trailer.has(b"ID") {
        let id = random_bytes::<16>()?;
        document.trailer.set(
            "ID",
            Object::Array(vec![
                Object::String(id.to_vec(), StringFormat::Hexadecimal),
                Object::String(id.to_vec(), StringFormat::Hexadecimal),
            ]),
        );
    }
    let user = encryption.user_password.as_str();
    let owner = if encryption.owner_password.is_empty() {
        user
    } else {
        encryption.owner_password.as_str()
    };
    let permissions = Permissions::from_bits_truncate(encryption.permissions as u64);
    let filters = |filter: Arc<dyn CryptFilter>| BTreeMap::from([(b"StdCF".to_vec(), filter)]);
    let key = random_bytes::<32>()?;
    let version = match encryption.algorithm {
        PdfNativeEncryptionAlgorithm::Rc4_128 => EncryptionVersion::V2 {
            document,
            owner_password: owner,
            user_password: user,
            key_length: 128,
            permissions,
        },
        PdfNativeEncryptionAlgorithm::Aes128 => EncryptionVersion::V4 {
            document,
            encrypt_metadata: encryption.encrypt_metadata,
            crypt_filters: filters(Arc::new(Aes128CryptFilter)),
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner,
            user_password: user,
            permissions,
        },
        PdfNativeEncryptionAlgorithm::Aes256 => EncryptionVersion::V5 {
            encrypt_metadata: encryption.encrypt_metadata,
            crypt_filters: filters(Arc::new(Aes256CryptFilter)),
            file_encryption_key: &key,
            stream_filter: b"StdCF".to_vec(),
            string_filter: b"StdCF".to_vec(),
            owner_password: owner,
            user_password: user,
            permissions,
        },
    };
    let state = EncryptionState::try_from(version).map_err(error)?;
    match encryption.algorithm {
        PdfNativeEncryptionAlgorithm::Rc4_128 => raise_version(document, "1.4"),
        PdfNativeEncryptionAlgorithm::Aes128 => raise_version(document, "1.6"),
        PdfNativeEncryptionAlgorithm::Aes256 => {
            raise_version(document, "1.7");
            if document.version == "1.7" {
                let mut adbe = Dictionary::new();
                adbe.set("BaseVersion", Object::Name(b"1.7".to_vec()));
                adbe.set("ExtensionLevel", Object::Integer(8));
                let mut extensions = Dictionary::new();
                extensions.set("ADBE", Object::Dictionary(adbe));
                if let Ok(catalog) = document.catalog_mut() {
                    catalog.set("Extensions", Object::Dictionary(extensions));
                }
            }
        }
    }
    document.encrypt(&state).map_err(error)
}
