//! Projects of the first versions of AMC, without databases.

use std::{fs, path::Path};

use amc_project::{Error, Module, Project, Status};
use rusqlite::types::Value;

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn old_project(root: &Path) {
    write(root, "options.xml", "<projet/>");
    write(
        root,
        "mep/mep-1-2-53.xml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
        <mep id="+1/2/53+" src="sujet.pdf" page="2" dpi="300" tx="2480" ty="3508" diametremarque="47.2">
          <coin id="1"><x>10.5</x><y>20</y></coin>
          <nom xmin="1" xmax="2" ymin="3" ymax="4"/>
          <case question="7" reponse="1" xmin="1" xmax="2" ymin="3" ymax="4"/>
          <chiffre n="1" i="12" xmin="1" xmax="2" ymin="3" ymax="4"/>
        </mep>"#,
    );
    write(
        root,
        "cr/analyse-1-2-53.xml",
        r#"<analyse id="+1/2/53+" src="scan.png">
          <transformation><mse>0.5</mse><parametres><a>1</a><b>0</b></parametres></transformation>
          <cadre><coin id="1"><x>1</x><y>2</y></coin></cadre>
          <nom><coin id="1"><x>3</x><y>4</y></coin></nom>
          <case id="7.1" question="7" reponse="1" pixels="100" pixelsnoirs="60">
            <coin id="1"><x>5</x><y>6</y></coin></case>
          <casetest id="7.1"><coin id="1"><x>7</x><y>8</y></coin></casetest>
        </analyse>"#,
    );
    write(
        root,
        "cr/analyse-1-2-53-manuelle.xml",
        r#"<analyse id="+1/2/53+" manuel="1"><case id="7.1" question="7" reponse="1" r="0"/></analyse>"#,
    );
    write(root, "cr/zooms/1-2/7-1.png", "image");
    write(root, "cr/nom-1-2-53.jpg", "name");
    write(
        root,
        "bareme.xml",
        r#"<bareme main="SUF=2"><etudiant id="defaut"><question id="S" bareme="b=2"/></etudiant>
          <etudiant id="1"><question id="7" titre="capital" multiple="0" indicative="0" bareme="b=3">
            <reponse id="1" bonne="1"/></question></etudiant></bareme>"#,
    );
    write(
        root,
        "notes.xml",
        r#"<notes seuil="0.2" notemax="20"><copie id="max"><total note="20"/></copie>
          <copie id="1"><total total="3" max="3" note="20"/>
            <question id="capital" note="3" max="3" raison=""/><code id="etu">12</code></copie></notes>"#,
    );
    // Neither UTF-8 nor declared.
    let association =
        b"<association liste_key='id'><copie id='1' manuel='Zo\xe9' auto='12'/></association>";
    fs::write(root.join("association.xml"), association).unwrap();
}

fn rows(project: &Project, module: Module, sql: &str) -> Vec<Vec<Value>> {
    let db = project.current(module).unwrap();
    let mut statement = db.prepare(sql).unwrap();
    let columns = statement.column_count();
    let rows = statement.query_map([], |row| (0..columns).map(|i| row.get(i)).collect());
    rows.unwrap().map(Result::unwrap).collect()
}

#[test]
fn converts_the_xml_files() {
    let folder = tempfile::tempdir().unwrap();
    old_project(folder.path());
    let project = Project::open(folder.path()).unwrap();

    // Nothing can be used, nor created empty, before the conversion.
    let layout = project.module(Module::Layout).unwrap().unwrap();
    assert_eq!((layout.version, layout.status), (0, Status::Older));
    assert!(matches!(
        project.current(Module::Scoring),
        Err(Error::TooOld(_))
    ));
    assert!(matches!(
        project.create(Module::Association),
        Err(Error::TooOld(_))
    ));
    assert!(!folder.path().join("data").exists());

    let upgraded = project.upgrade().unwrap();
    assert_eq!(upgraded.len(), 4);
    assert!(upgraded.iter().all(|u| u.from == 0 && u.backup.is_none()));
    assert!(project.upgrade().unwrap().is_empty());
    let summary = project.summary().unwrap();
    assert_eq!((summary.pages, summary.questions), (1, 1));
    assert_eq!((summary.captured_pages, summary.marks), (1, 1));

    let text = |text: &str| Value::Text(text.into());
    let (int, real) = (Value::Integer, Value::Real);
    assert_eq!(
        rows(
            &project,
            Module::Layout,
            "SELECT checksum,dpi,src,x,zone,answer,digitid,name FROM layout_page
             JOIN layout_source JOIN layout_mark JOIN layout_zone JOIN layout_box JOIN layout_digit JOIN layout_question"
        ),
        [[
            int(53),
            real(300.),
            text("sujet.pdf"),
            real(10.5),
            text("__n"),
            int(1),
            int(12),
            text("capital")
        ]]
    );
    assert_eq!(
        rows(
            &project,
            Module::Capture,
            "SELECT src,mse,a,timestamp_auto>0,timestamp_manual>0,created_at IN (timestamp_auto,timestamp_manual) FROM capture_page"
        ),
        [[
            text("scan.png"),
            real(0.5),
            real(1.),
            int(1),
            int(1),
            int(1)
        ]]
    );
    assert_eq!(
        rows(
            &project,
            Module::Capture,
            "SELECT z.type,black,manual,image,imagedata,p.type,x FROM capture_zone z
             JOIN capture_position p USING (zoneid) ORDER BY z.type,p.type"
        ),
        [
            vec![
                int(1),
                int(-1),
                real(-1.),
                Value::Null,
                Value::Null,
                int(1),
                real(1.)
            ],
            vec![
                int(2),
                int(-1),
                real(-1.),
                text("nom-1-2-53.jpg"),
                Value::Null,
                int(1),
                real(3.)
            ],
            vec![
                int(4),
                int(60),
                real(0.),
                text(""),
                Value::Blob(b"image".into()),
                int(1),
                real(5.)
            ],
            vec![
                int(4),
                int(60),
                real(0.),
                text(""),
                Value::Blob(b"image".into()),
                int(2),
                real(7.)
            ],
        ]
    );
    assert_eq!(
        rows(
            &project,
            Module::Scoring,
            "SELECT d.strategy,m.strategy,q.strategy,correct,mark,s.question,score,c.value
             FROM scoring_default d JOIN scoring_main m JOIN scoring_question q JOIN scoring_answer
             JOIN scoring_mark JOIN scoring_score s JOIN scoring_code c WHERE d.type=1"
        ),
        [[
            text("b=2"),
            text("SUF=2"),
            text("b=3"),
            int(1),
            real(20.),
            int(7),
            real(3.),
            text("12")
        ]]
    );
    assert_eq!(
        rows(
            &project,
            Module::Association,
            "SELECT student,manual,auto FROM association_association"
        ),
        [[int(1), text("Zoé"), text("12")]]
    );
}

#[test]
fn leaves_nothing_after_an_error() {
    let folder = tempfile::tempdir().unwrap();
    old_project(folder.path());
    write(folder.path(), "mep/z.xml", "<mep id=");
    let project = Project::open(folder.path()).unwrap();
    assert!(matches!(project.upgrade(), Err(Error::Xml { .. })));
    let left = fs::read_dir(folder.path().join("data")).unwrap();
    assert_eq!(left.count(), 0);

    fs::remove_file(folder.path().join("mep/z.xml")).unwrap();
    assert_eq!(project.upgrade().unwrap().len(), 4);
}
