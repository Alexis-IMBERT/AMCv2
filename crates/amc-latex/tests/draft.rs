//! Changes of a source in the application.

use std::fs;

use amc_latex::{Error, Settings, preview, save_source, source_text};
use amc_project::Project;

const SOURCE: &str =
    "#import \"amc.typ\": *\n#show: exam.with(copies: 5)\n#question(\"a\", good[1])[A]\n";

#[test]
fn a_draft_is_shown_and_saved() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
    write("exam.typ", SOURCE);
    write(
        "options.xml",
        "<?xml version=\"1.0\"?><projetAMC><texsrc>%PROJET/exam.typ</texsrc><filter>typst</filter></projetAMC>",
    );
    let project = Project::open(folder.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    assert_eq!(source_text(&settings).unwrap(), SOURCE);
    let changed = SOURCE.replace("[A]", "[What?]");
    for with_answers in [false, true] {
        let shown = preview(&project, &settings, changed.clone(), with_answers).unwrap();
        assert_eq!((shown.pages.len(), shown.mistakes.len()), (1, 0));
    }
    // Nothing is written before it is asked.
    assert_eq!(source_text(&settings).unwrap(), SOURCE);
    save_source(&settings, SOURCE, &changed).unwrap();
    assert_eq!(source_text(&settings).unwrap(), changed);
    // Another program wrote in the file.
    let failed = save_source(&settings, SOURCE, "lost");
    assert!(matches!(failed, Err(Error::SourceChanged)));
    assert_eq!(source_text(&settings).unwrap(), changed);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}
