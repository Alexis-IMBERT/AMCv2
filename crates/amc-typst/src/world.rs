//! What a source can read.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};

use typst::{
    Library, LibraryExt, World,
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime, Dict, Duration},
    syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot},
    text::{Font, FontBook},
    utils::LazyHash,
};
use typst_kit::{
    files::{FileLoader, FileStore},
    fonts::{self, FontStore},
};

use crate::{Error, LIBRARY, LIBRARY_NAME, Result};

/// Those of the program, then those of the system.
static FONTS: LazyLock<FontStore> = LazyLock::new(|| {
    let mut store = FontStore::new();
    store.extend(fonts::embedded());
    store.extend(fonts::system());
    store
});

struct Files {
    root: PathBuf,
    /// The source, if it is not that of the file.
    text: Option<(FileId, Bytes)>,
}

impl Files {
    fn path(&self, id: FileId) -> FileResult<PathBuf> {
        if *id.root() != VirtualRoot::Project {
            // Nothing is downloaded.
            return Err(FileError::Other(Some(
                "packages cannot be used in the subjects yet".into(),
            )));
        }
        let path = id.vpath().realize(&self.root)?;
        let real = path
            .canonicalize()
            .map_err(|error| FileError::from_io(error, &path))?;
        // A link could lead elsewhere.
        if real.starts_with(&self.root) {
            Ok(real)
        } else {
            Err(FileError::AccessDenied)
        }
    }
}

impl FileLoader for Files {
    fn load(&self, id: FileId) -> FileResult<Bytes> {
        if let Some((_, text)) = self.text.as_ref().filter(|(main, _)| *main == id) {
            return Ok(text.clone());
        }
        let content = self.path(id).and_then(|path| {
            fs::read(&path)
                .map(Bytes::new)
                .map_err(|error| FileError::from_io(error, &path))
        });
        match content {
            // From any folder of the project.
            Err(FileError::NotFound(_)) if id.vpath().file_name() == Some(LIBRARY_NAME) => {
                Ok(Bytes::from_string(LIBRARY))
            }
            content => content,
        }
    }
}

pub(crate) struct Folder {
    library: LazyHash<Library>,
    files: FileStore<Files>,
    main: FileId,
}

impl Folder {
    pub fn new(root: &Path, source: &Path, text: Option<String>, inputs: Dict) -> Result<Self> {
        let outside = || Error::Outside {
            source_file: source.to_owned(),
            root: root.to_owned(),
        };
        let root = root.canonicalize().map_err(|_| outside())?;
        let path = source.canonicalize().map_err(|_| outside())?;
        let path = VirtualPath::virtualize(&root, &path).map_err(|_| outside())?;
        let main = RootedPath::new(VirtualRoot::Project, path).intern();
        let text = text.map(|text| (main, Bytes::from_string(text)));
        Ok(Self {
            library: LazyHash::new(Library::builder().with_inputs(inputs).build()),
            files: FileStore::new(Files { root, text }),
            main,
        })
    }

    pub fn inputs(&mut self) -> BTreeSet<PathBuf> {
        let (files, ids) = self.files.dependencies();
        ids.filter_map(|id| files.path(id).ok()).collect()
    }
}

impl World for Folder {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        FONTS.book()
    }
    fn main(&self) -> FileId {
        self.main
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        self.files.source(id)
    }
    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.files.file(id)
    }
    fn font(&self, index: usize) -> Option<Font> {
        FONTS.font(index)
    }
    /// In universal time: an exam that shows the date is not made at midnight.
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        let (year, month, day) = civil((seconds / 86_400) as i64);
        Datetime::from_ymd(year, month, day)
    }
}

/// The date of a day counted from 1970-01-01.
fn civil(days: i64) -> (i32, u8, u8) {
    // The years start in March, so that the leap day is the last one.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year as i32, month as u8, day as u8)
}

#[cfg(test)]
mod tests {
    use super::civil;

    #[test]
    fn dates() {
        for (days, date) in [
            (0, (1970, 1, 1)),
            (11_016, (2000, 2, 29)),
            (20_812, (2026, 12, 25)),
            (-1, (1969, 12, 31)),
        ] {
            assert_eq!(civil(days), date);
        }
    }
}
