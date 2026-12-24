use std::{
    ops::Deref,
    path::{Path, PathBuf},
};

use rusqlite::Connection;
use serde::Serialize;

use crate::{
    Error, Module, Options, Preferences, Result, Shortcuts, Status,
    database::{create, open, version},
    legacy,
    upgrade::{self, Upgraded},
};

const OPTIONS: &str = "options.xml";

/// A project folder, opened without modifying it.
#[derive(Debug)]
pub struct Project {
    directory: PathBuf,
    options: Options,
    shortcuts: Shortcuts,
    /// Folder of the databases, if it is not the one of the options.
    data: Option<PathBuf>,
}

/// A subject that was replaced by another one, kept to mark its sheets.
#[derive(Debug)]
pub struct Version {
    pub number: u32,
    /// A complete project, with the databases and the scans of this subject.
    pub project: Project,
}

/// A subject of a project, with its sheets.
#[derive(Debug)]
pub enum Subject<'a> {
    Current(&'a Project),
    Kept(Version),
}

impl Subject<'_> {
    /// Number of the subject, if another one replaced it.
    pub fn number(&self) -> Option<u32> {
        match self {
            Self::Current(_) => None,
            Self::Kept(version) => Some(version.number),
        }
    }
}

impl Deref for Subject<'_> {
    type Target = Project;

    fn deref(&self) -> &Project {
        match self {
            Self::Current(project) => project,
            Self::Kept(version) => &version.project,
        }
    }
}

/// State of one database of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModuleSummary {
    pub module: Module,
    pub version: u32,
    pub status: Status,
}

/// What the project contains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    /// Databases that exist. A project that was never prepared has none.
    pub modules: Vec<ModuleSummary>,
    /// Student sheets in the subject.
    pub sheets: u64,
    /// Pages in the subject.
    pub pages: u64,
    pub questions: u64,
    /// Pages with automatic or manual data capture.
    pub captured_pages: u64,
    /// Scans that could not be recognized.
    pub failed_scans: u64,
    pub marks: u64,
    /// Sheets associated with a student.
    pub associated: u64,
}

impl Project {
    pub fn open(directory: &Path) -> Result<Self> {
        let directory = std::path::absolute(directory).map_err(Error::io(directory))?;
        let options_file = directory.join(OPTIONS);
        if !options_file.is_file() {
            return Err(Error::NotAProject(directory));
        }
        Ok(Self {
            options: Options::read(&options_file)?,
            shortcuts: Shortcuts::new(&directory),
            directory,
            data: None,
        })
    }

    /// Uses the preferences of the user for what the project does not choose.
    pub fn with_preferences(mut self, preferences: Preferences) -> Self {
        self.options.set_preferences(preferences.options());
        self
    }

    /// The same project, with databases that are elsewhere and contain all its
    /// subjects.
    pub fn with_data_directory(&self, data: &Path) -> Self {
        Self {
            directory: self.directory.clone(),
            options: self.options.clone(),
            shortcuts: self.shortcuts.clone(),
            data: Some(data.to_owned()),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn options_path(&self) -> PathBuf {
        self.directory.join(OPTIONS)
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// The same project with other options, which are not stored. Those of the
    /// user stay.
    pub fn with_options(&self, mut options: Options) -> Self {
        options.share_preferences(&self.options);
        Self {
            options,
            directory: self.directory.clone(),
            shortcuts: self.shortcuts.clone(),
            data: self.data.clone(),
        }
    }

    /// Changes some options in `options.xml`, which keeps the others. If AMC has
    /// the project open, it may write its own values later.
    pub fn set_options(&mut self, values: &[(&str, &str)]) -> Result<()> {
        // The file may be a link: the link must stay.
        let path = self.options_path();
        let path = path.canonicalize().map_err(Error::io(&path))?;
        // It may also have changed since the project was opened.
        let content = std::fs::read_to_string(&path).map_err(Error::io(&path))?;
        let xml = |source| Error::Xml {
            path: path.clone(),
            source,
        };
        let edited = Options::edit(&content, values).map_err(xml)?;
        let mut options = Options::parse(&edited).map_err(xml)?;
        for (key, value) in values {
            if options.own_text(key) != Some(value) {
                return Err(Error::InvalidOption((*key).to_owned()));
            }
        }
        if edited != content {
            // The file is never half written, and keeps its permissions.
            let new = path.with_extension(format!("xml.new{}", std::process::id()));
            std::fs::copy(&path, &new)
                .and_then(|_| std::fs::write(&new, edited))
                .and_then(|()| std::fs::rename(&new, &path))
                .map_err(|source| {
                    let _ = std::fs::remove_file(&new);
                    Error::Io { path, source }
                })?;
        }
        options.share_preferences(&self.options);
        self.options = options;
        Ok(())
    }

    pub fn shortcuts(&self) -> &Shortcuts {
        &self.shortcuts
    }

    /// Folder of the databases.
    pub fn data_directory(&self) -> PathBuf {
        if let Some(data) = &self.data {
            return data.clone();
        }
        let data = self.options.text("data").filter(|data| !data.is_empty());
        self.shortcuts.resolve(data.unwrap_or("data"))
    }

    /// Folder of the images made from the scans.
    pub fn report_directory(&self) -> PathBuf {
        let reports = self.options.text("cr").filter(|cr| !cr.is_empty());
        self.shortcuts.resolve(reports.unwrap_or("cr"))
    }

    pub fn database_path(&self, module: Module) -> PathBuf {
        self.data_directory().join(format!("{module}.sqlite"))
    }

    /// Folder of the subjects that were replaced. AMC does not use it.
    pub fn versions_directory(&self) -> PathBuf {
        self.directory.join("versions")
    }

    /// The subjects that were replaced, from the first one.
    pub fn versions(&self) -> Result<Vec<Version>> {
        if self.data.is_some() {
            return Ok(Vec::new());
        }
        let directory = self.versions_directory();
        let entries = match std::fs::read_dir(&directory) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries.map_err(Error::io(&directory))?,
        };
        let mut versions = Vec::new();
        for entry in entries {
            let entry = entry.map_err(Error::io(&directory))?;
            let Some(number) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
                continue;
            };
            let mut project = match Self::open(&entry.path()) {
                // Somebody else made this folder.
                Err(Error::NotAProject(_)) => continue,
                project => project?,
            };
            project.options.share_preferences(&self.options);
            versions.push(Version { number, project });
        }
        versions.sort_by_key(|version| version.number);
        Ok(versions)
    }

    /// The subject that has a sheet: the current one, unless only one that was
    /// kept has it.
    pub fn subject_of(&self, sheet: i64) -> Result<Subject<'_>> {
        let versions = self.versions()?;
        if !versions.is_empty() && !self.has_sheet(sheet)? {
            for version in versions {
                if version.project.has_sheet(sheet)? {
                    return Ok(Subject::Kept(version));
                }
            }
        }
        Ok(Subject::Current(self))
    }

    /// All the subjects, from the first one to the current one.
    pub fn subjects(&self) -> Result<Vec<Subject<'_>>> {
        let kept = self.versions()?.into_iter().map(Subject::Kept);
        Ok(kept.chain([Subject::Current(self)]).collect())
    }

    /// The subjects with captured pages, from the first one, or the current one
    /// if there is none.
    pub fn captured_subjects(&self) -> Result<Vec<Subject<'_>>> {
        let mut captured = Vec::new();
        for subject in self.subjects()? {
            if subject.has_captures()? {
                captured.push(subject);
            }
        }
        if captured.is_empty() {
            captured.push(Subject::Current(self));
        }
        Ok(captured)
    }

    fn has_captures(&self) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM capture_page)";
        match self.current(Module::Capture) {
            Err(Error::Missing(_)) => Ok(false),
            db => db?
                .query_row(sql, [], |row| row.get(0))
                .map_err(Error::sql(Module::Capture)),
        }
    }

    fn has_sheet(&self, sheet: i64) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM layout_page WHERE student=?)";
        match self.current(Module::Layout) {
            Err(Error::Missing(_)) => Ok(false),
            db => db?
                .query_row(sql, [sheet], |row| row.get(0))
                .map_err(Error::sql(Module::Layout)),
        }
    }

    /// Opens a database in read-only mode, whatever its version.
    pub fn database(&self, module: Module) -> Result<Connection> {
        self.check_converted(module)?;
        open(module, &self.database_path(module), false)
    }

    /// Fails if the content of a database is still in the XML files of the
    /// first versions of AMC: it must not be used as if it was empty.
    fn check_converted(&self, module: Module) -> Result<()> {
        if self.legacy_files(module)?.is_empty() {
            Ok(())
        } else {
            Err(Error::TooOld(module))
        }
    }

    /// XML files to convert to a database that does not exist.
    fn legacy_files(&self, module: Module) -> Result<Vec<PathBuf>> {
        if self.database_path(module).is_file() {
            return Ok(Vec::new());
        }
        legacy::sources(module, &self.data_directory())
    }

    /// Opens a database in read-only mode, in the supported version only.
    pub fn current(&self, module: Module) -> Result<Connection> {
        let connection = self.database(module)?;
        check_version(module, &connection)?;
        Ok(connection)
    }

    /// Creates a database if it does not exist: AMC only does so when it first
    /// needs it.
    pub fn create(&self, module: Module) -> Result<()> {
        let path = self.database_path(module);
        if path.is_file() {
            return Ok(());
        }
        self.check_converted(module)?;
        let directory = self.data_directory();
        std::fs::create_dir_all(&directory).map_err(Error::io(directory))?;
        create(module, &path)
    }

    /// Opens a database for writing, with others attached under their own name,
    /// so that one transaction covers all of them.
    ///
    /// They must all be in the supported version.
    pub fn writable(&self, main: Module, attached: &[Module]) -> Result<Connection> {
        self.check_converted(main)?;
        let connection = open(main, &self.database_path(main), true)?;
        for module in attached {
            self.check_converted(*module)?;
            let path = self.database_path(*module);
            if !path.is_file() {
                return Err(Error::Missing(*module));
            }
            connection
                .execute(&format!("ATTACH ? AS {module}"), [path.to_string_lossy()])
                .map_err(Error::sql(*module))?;
        }
        for module in std::iter::once(&main).chain(attached) {
            check_version(*module, &connection)?;
        }
        Ok(connection)
    }

    /// State of a database, or `None` if it does not exist. The version is 0 if
    /// the content is still in XML files.
    pub fn module(&self, module: Module) -> Result<Option<ModuleSummary>> {
        if !self.legacy_files(module)?.is_empty() {
            return Ok(Some(ModuleSummary {
                module,
                version: 0,
                status: Status::Older,
            }));
        }
        let connection = match self.database(module) {
            Err(Error::Missing(_)) => return Ok(None),
            connection => connection?,
        };
        let version = version(module, &connection)?;
        Ok(Some(ModuleSummary {
            module,
            version,
            status: Status::new(module, version),
        }))
    }

    pub fn summary(&self) -> Result<Summary> {
        let mut modules = Vec::new();
        for module in Module::ALL {
            modules.extend(self.module(module)?);
        }
        Ok(Summary {
            modules,
            sheets: self.count(
                Module::Layout,
                "SELECT COUNT(DISTINCT student) FROM layout_page",
            )?,
            pages: self.count(Module::Layout, "SELECT COUNT(*) FROM layout_page")?,
            questions: self.count(Module::Layout, "SELECT COUNT(*) FROM layout_question")?,
            captured_pages: self.count(
                Module::Capture,
                "SELECT COUNT(*) FROM capture_page WHERE timestamp_auto>0 OR timestamp_manual>0",
            )?,
            failed_scans: self.count(Module::Capture, "SELECT COUNT(*) FROM capture_failed")?,
            marks: self.count(Module::Scoring, "SELECT COUNT(*) FROM scoring_mark")?,
            associated: self.count(
                Module::Association,
                "SELECT COUNT(*) FROM association_association WHERE COALESCE(manual,auto,'')<>''",
            )?,
        })
    }

    fn count(&self, module: Module, sql: &str) -> Result<u64> {
        let connection = match self.database(module) {
            Err(Error::Missing(_) | Error::TooOld(_)) => return Ok(0),
            connection => connection?,
        };
        let count: i64 = connection
            .query_row(sql, [], |row| row.get(0))
            .map_err(Error::sql(module))?;
        Ok(count.unsigned_abs())
    }

    /// Copies all the databases to `amcv2-backup` in the data folder.
    pub fn back_up(&self) -> Result<Vec<PathBuf>> {
        let mut copies = Vec::new();
        for module in Module::ALL {
            match self.database(module) {
                Err(Error::Missing(_) | Error::TooOld(_)) => {}
                connection => {
                    let path = self.database_path(module);
                    copies.push(upgrade::back_up(module, &path, &connection?)?);
                }
            }
        }
        Ok(copies)
    }

    /// Copies a database to a new file. Unlike a copy of the file, this is right
    /// even if AMC is writing.
    pub fn copy_database(&self, module: Module, to: &Path) -> Result<()> {
        self.database(module)?
            .execute("VACUUM INTO ?", [to.to_string_lossy()])
            .map_err(Error::sql(module))?;
        Ok(())
    }

    /// Upgrades the databases written by an older AMC, as AMC itself does.
    ///
    /// Each database is first copied to `amcv2-backup` in the data folder. Those
    /// that do not exist are made from the XML files of the first versions of
    /// AMC, if there are some.
    /// Nothing is modified if one of them is newer than the supported version.
    /// After an upgrade, older versions of AMC may no longer use the project.
    pub fn upgrade(&self) -> Result<Vec<Upgraded>> {
        let mut older = Vec::new();
        for module in Module::ALL {
            match self.module(module)? {
                Some(m) if m.status == Status::Newer => {
                    return Err(Error::too_new(module, m.version));
                }
                Some(m) if m.status == Status::Older => older.push(module),
                _ => {}
            }
        }
        older
            .into_iter()
            .map(|module| {
                let path = self.database_path(module);
                let files = self.legacy_files(module)?;
                if files.is_empty() {
                    return upgrade::run(module, &path);
                }
                legacy::convert(module, &path, &files)?;
                Ok(Upgraded {
                    module,
                    from: 0,
                    to: module.current_version(),
                    backup: None,
                })
            })
            .collect()
    }
}

fn check_version(module: Module, connection: &Connection) -> Result<()> {
    let found = version(module, connection)?;
    match Status::new(module, found) {
        Status::Current => Ok(()),
        Status::Older => Err(Error::TooOld(module)),
        Status::Newer => Err(Error::too_new(module, found)),
    }
}
