//! Pages of the subject, copied to a new file.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::RangeInclusive,
    path::Path,
    sync::Arc,
};

use lopdf::{
    Dictionary, Document, EncryptionState, EncryptionVersion, Object, ObjectId, Permissions,
    dictionary,
    encryption::crypt_filters::{Aes256CryptFilter, CryptFilter},
};

use crate::{Error, Result};

/// Attributes that a page can get from the nodes above it.
const INHERITED: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];
/// What the whole document says about the pages. `ViewerPreferences` can ask
/// not to change the scale when printing.
const CATALOG: [&[u8]; 3] = [b"OCProperties", b"ViewerPreferences", b"Lang"];

pub struct Passwords {
    pub user: String,
    /// The first one if empty.
    pub owner: String,
}

/// The PDF file with all the sheets.
pub struct Subject {
    document: Document,
    pages: Vec<ObjectId>,
}

impl Subject {
    pub fn read(path: &Path) -> Result<Self> {
        let failed = |reason: String| Error::Read {
            path: path.to_owned(),
            reason,
        };
        let document = Document::load(path).map_err(|error| failed(error.to_string()))?;
        if document.is_encrypted() || document.was_encrypted() {
            return Err(failed("this PDF file has a password".into()));
        }
        let pages = document.page_iter().collect();
        Ok(Self { document, pages })
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// PDF file with these pages, from 1, in this order.
    pub fn extract(
        &self,
        ranges: &[RangeInclusive<usize>],
        passwords: Option<&Passwords>,
    ) -> Result<Vec<u8>> {
        let pages = ranges.iter().cloned().flatten();
        let pages: Vec<_> = pages.map(|page| self.pages[page - 1]).collect();
        self.write(&pages, passwords)
            .map_err(|error| Error::Pdf(error.to_string()))
    }

    fn write(&self, pages: &[ObjectId], passwords: Option<&Passwords>) -> lopdf::Result<Vec<u8>> {
        let mut copy = Copy::new(self, pages);
        let root = copy.target.new_object_id();
        for page in pages {
            copy.page(*page, root)?;
        }
        let kids = pages.iter().map(|page| copy.ids[page].into());
        let tree = dictionary! {
            "Type" => "Pages",
            "Count" => pages.len() as i64,
            "Kids" => kids.collect::<Vec<Object>>(),
        };
        let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => root };
        if let Ok(source) = self.document.catalog() {
            for key in CATALOG {
                if let Ok(value) = source.get(key) {
                    catalog.set(key, copy.value(value));
                }
            }
            if let Some(form) = copy.form(source) {
                catalog.set("AcroForm", form);
            }
        }
        copy.finish();
        let mut target = copy.target;
        target.objects.insert(root, tree.into());
        let catalog = target.add_object(catalog);
        target.trailer.set("Root", catalog);
        if let Ok(id) = self.document.trailer.get(b"ID") {
            target.trailer.set("ID", id.clone());
        }
        if let Some(passwords) = passwords {
            encrypt(&mut target, passwords)?;
        }
        let mut bytes = Vec::new();
        target.save_to(&mut bytes)?;
        Ok(bytes)
    }
}

/// Copies the objects that some pages use.
struct Copy<'a> {
    source: &'a Document,
    target: Document,
    /// New numbers of the objects.
    ids: HashMap<ObjectId, ObjectId>,
    /// Pages that are not copied: links to them are removed.
    others: HashSet<ObjectId>,
    /// Objects that have a number, but are not copied yet.
    waiting: Vec<ObjectId>,
}

impl<'a> Copy<'a> {
    fn new(subject: &'a Subject, pages: &[ObjectId]) -> Self {
        let mut target = Document::with_version(subject.document.version.clone());
        let ids: HashMap<_, _> = pages
            .iter()
            .map(|page| (*page, target.new_object_id()))
            .collect();
        let others = subject.pages.iter().copied();
        Self {
            source: &subject.document,
            target,
            others: others.filter(|page| !ids.contains_key(page)).collect(),
            ids,
            waiting: Vec::new(),
        }
    }

    fn page(&mut self, page: ObjectId, root: ObjectId) -> lopdf::Result<()> {
        let source = self.source.get_dictionary(page)?;
        let mut copy = Dictionary::new();
        for (key, value) in source {
            // The structure of the document and its articles are not copied.
            if !matches!(key.as_slice(), b"Parent" | b"StructParents" | b"B") {
                copy.set(key.clone(), self.value(value));
            }
        }
        for key in INHERITED {
            let mut node = source;
            // The limit is for files with a loop.
            for _ in 0..self.source.objects.len() {
                if let Ok(value) = node.get(key) {
                    copy.set(key, self.value(value));
                    break;
                }
                let parent = node.get(b"Parent").and_then(Object::as_reference);
                let Ok(parent) = parent.and_then(|id| self.source.get_dictionary(id)) else {
                    break;
                };
                node = parent;
            }
        }
        copy.set("Parent", root);
        self.target.objects.insert(self.ids[&page], copy.into());
        Ok(())
    }

    /// Same value, with the new numbers of the objects.
    fn value(&mut self, value: &Object) -> Object {
        match value {
            Object::Reference(id) if self.others.contains(id) => Object::Null,
            Object::Reference(id) => self.id(*id).into(),
            Object::Array(values) => {
                let values = values.iter().map(|value| self.value(value));
                values.collect::<Vec<_>>().into()
            }
            Object::Dictionary(source) => self.dictionary(source).into(),
            Object::Stream(stream) => {
                let mut stream = stream.clone();
                stream.dict = self.dictionary(&stream.dict);
                stream.into()
            }
            value => value.clone(),
        }
    }

    fn dictionary(&mut self, source: &Dictionary) -> Dictionary {
        let values = source.iter();
        values
            .map(|(key, value)| (key.clone(), self.value(value)))
            .collect()
    }

    fn id(&mut self, id: ObjectId) -> ObjectId {
        if let Some(id) = self.ids.get(&id) {
            return *id;
        }
        let new = self.target.new_object_id();
        self.ids.insert(id, new);
        self.waiting.push(id);
        new
    }

    /// Copies all the objects that were met.
    fn finish(&mut self) {
        while let Some(id) = self.waiting.pop() {
            let object = self
                .source
                .get_object(id)
                .map_or(Object::Null, |object| self.value(object));
            self.target.objects.insert(self.ids[&id], object);
        }
    }

    /// The form, with the fields of the copied pages only.
    fn form(&mut self, catalog: &Dictionary) -> Option<Object> {
        let source = self.source;
        let read = |value: &'a Object| source.dereference(value).ok().map(|(_, value)| value);
        let form = catalog.get(b"AcroForm").ok()?;
        let (_, form) = source.dereference(form).ok()?;
        let form = form.as_dict().ok()?;
        // Fields without a parent, above those of the pages.
        let mut roots = HashSet::new();
        for page in self.ids.keys() {
            let page = source.get_dictionary(*page);
            let Some(notes) = page.ok().and_then(|page| read(page.get(b"Annots").ok()?)) else {
                continue;
            };
            for note in notes.as_array().into_iter().flatten() {
                let Ok(mut id) = note.as_reference() else {
                    continue;
                };
                for _ in 0..source.objects.len() {
                    let field = source.get_dictionary(id);
                    let parent = field.and_then(|field| field.get(b"Parent")?.as_reference());
                    let Ok(parent) = parent else { break };
                    id = parent;
                }
                roots.insert(id);
            }
        }
        let mut copy = Dictionary::new();
        for (key, value) in form {
            match key.as_slice() {
                b"Fields" => {
                    let fields = source.dereference(value).ok()?.1.as_array().ok()?;
                    let fields = fields.iter().filter(|field| {
                        let id = field.as_reference();
                        id.is_ok_and(|id| roots.contains(&id))
                    });
                    let fields: Vec<_> = fields.map(|field| self.value(field)).collect();
                    copy.set("Fields", fields);
                }
                // Made for programs that sign or compute.
                b"CO" | b"XFA" | b"SigFlags" => {}
                _ => copy.set(key.clone(), self.value(value)),
            }
        }
        Some(copy.into())
    }
}

/// With AES-256, like AMC with qpdf.
fn encrypt(document: &mut Document, passwords: &Passwords) -> lopdf::Result<()> {
    let mut key = [0; 32];
    getrandom::fill(&mut key).map_err(std::io::Error::from)?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let owner = match passwords.owner.as_str() {
        "" => &passwords.user,
        owner => owner,
    };
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: owner,
        user_password: &passwords.user,
        permissions: Permissions::all(),
    })?;
    document.version = "2.0".into();
    document.encrypt(&state)
}
