//! New projects.

use std::{fs, io::Write, path::Path};

use amc_latex::{Error, Origin, Settings, create, is_portable, models};
use tempfile::TempDir;

fn folder() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn archive(path: &Path, files: &[(&str, &str)]) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    for (name, content) in files {
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(*name, options).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn starts_from_the_examples() {
    let folder = folder();
    let models = models();
    assert_eq!(models.len(), 18);
    for model in models {
        assert!(!model.title.is_empty() && !model.description.is_empty());
        let directory = folder.path().join(model.id.replace('/', "-"));
        let project = create(&directory, Origin::Model(model.id)).unwrap();
        let settings = Settings::from_project(&project).unwrap();
        assert!(settings.source.is_file(), "{}", model.id);
        assert!(project.data_directory().is_dir());
    }
    let error = create(&folder.path().join("a"), Origin::Model("en/none")).unwrap_err();
    assert!(matches!(error, Error::UnknownModel(_)), "{error}");
    assert!(!folder.path().join("a").exists());
}

#[test]
fn copies_a_source() {
    let folder = folder();
    let source = folder.path().join("été.tex");
    fs::write(&source, "content").unwrap();
    let directory = folder.path().join("new/Exam 1");
    let project = create(&directory, Origin::File(&source)).unwrap();
    assert_eq!(project.options().text("texsrc"), Some("%PROJET/été.tex"));
    assert_eq!(fs::read(directory.join("été.tex")).unwrap(), b"content");

    let error = create(&directory, Origin::File(&source)).unwrap_err();
    assert!(matches!(error, Error::AlreadyThere(_)), "{error}");
    for name in ["a*b", "a.", ".hidden"] {
        let error = create(&folder.path().join(name), Origin::File(&source)).unwrap_err();
        assert!(matches!(error, Error::InvalidName(_)), "{error}");
    }
    // On Windows, the first one is in the current folder of another disk.
    for name in [
        "a:b", "a/b", r"a\b", "", "..", "a ", "con", "Nul.txt", "COM1",
    ] {
        assert!(!is_portable(name), "{name}");
    }
    for name in ["Contrôle", "Console", "COM10", "port"] {
        assert!(is_portable(name), "{name}");
    }
    let image = folder.path().join("image.png");
    let error = create(&folder.path().join("b"), Origin::File(&image)).unwrap_err();
    assert!(matches!(error, Error::NotASource(_)), "{error}");
    // Nothing is left after the errors.
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[test]
fn extracts_an_archive() {
    let folder = folder();
    let zip = folder.path().join("exam.ZIP");
    let main = "% \\documentclass{old}\n\\documentclass{article}";
    archive(
        &zip,
        &[
            ("exam/tex/main.tex", main),
            ("exam/tex/questions.tex", "% \\documentclass{article}"),
            ("exam/tex/images/a.png", "image"),
            ("exam/tex/readme.txt", "text"),
            ("__MACOSX/exam/tex/._main.tex", main),
            ("../outside.tex", main),
        ],
    );
    let directory = folder.path().join("a");
    let project = create(&directory, Origin::File(&zip)).unwrap();
    assert_eq!(project.options().text("texsrc"), Some("%PROJET/main.tex"));
    assert!(directory.join("images/a.png").is_file());
    assert!(!folder.path().join("outside.tex").exists());

    // A project keeps its options.
    let options = "<projetAMC><texsrc>%PROJET/b.txt</texsrc><filter>plain</filter>\
                   <note_max>10</note_max></projetAMC>";
    archive(
        &zip,
        &[("a.tex", main), ("b.txt", ""), ("options.xml", options)],
    );
    let project = create(&folder.path().join("b"), Origin::File(&zip)).unwrap();
    assert_eq!(project.options().text("texsrc"), Some("%PROJET/b.txt"));
    assert_eq!(project.options().text("note_max"), Some("10"));

    // The source must be in the project.
    let outside = folder.path().join("outside.tex");
    fs::write(&outside, main).unwrap();
    for source in [outside.to_str().unwrap(), "%PROJET/../outside.tex"] {
        let options = format!("<projetAMC><texsrc>{source}</texsrc></projetAMC>");
        archive(&zip, &[("a.tex", main), ("options.xml", &options)]);
        let directory = folder.path().join("inside");
        let project = create(&directory, Origin::File(&zip)).unwrap();
        assert_eq!(project.options().text("texsrc"), Some("%PROJET/a.tex"));
        fs::remove_dir_all(&directory).unwrap();
    }

    archive(&zip, &[("a.tex", main), ("b.tex", main)]);
    let error = create(&folder.path().join("c"), Origin::File(&zip)).unwrap_err();
    assert!(error.to_string().ends_with(": a.tex, b.tex"), "{error}");
    archive(&zip, &[("a.png", "")]);
    let error = create(&folder.path().join("c"), Origin::File(&zip)).unwrap_err();
    assert!(matches!(error, Error::NoSource), "{error}");
    fs::write(&zip, "not an archive").unwrap();
    let error = create(&folder.path().join("c"), Origin::File(&zip)).unwrap_err();
    assert!(matches!(error, Error::Archive { .. }), "{error}");
    assert!(!folder.path().join("c").exists());
}
