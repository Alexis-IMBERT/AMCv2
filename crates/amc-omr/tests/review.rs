//! Shows what was read and corrects it by hand.

use std::{fs, path::Path};

use amc_omr::{
    Error, Page, SheetPage, Thresholds, page_boxes, read_pages, set_box, set_ticked, set_verified,
    undo_ticked,
};
use amc_project::{Module, Project};
use rusqlite::Connection;
use tempfile::TempDir;

const THRESHOLDS: Thresholds = Thresholds {
    low: 0.5,
    high: 1.0,
};

/// Two sheets of two pages, with a box each. Page 1 of sheet 1 was scanned.
fn exam() -> (TempDir, Project) {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::write(root.join("options.xml"), "<projetAMC/>").unwrap();
    fs::write(root.join("scan.png"), "").unwrap();
    let project = Project::open(root).unwrap();
    project.create(Module::Layout).unwrap();
    let layout = Connection::open(project.database_path(Module::Layout)).unwrap();
    let sql = "INSERT INTO layout_question VALUES (1,'first'),(2,'second');
        INSERT INTO layout_page (student,page,subjectpage,width,height)
          VALUES (1,1,1,100,200),(1,2,2,100,200),(2,1,3,100,200),(2,2,4,100,200);
        INSERT INTO layout_box (student,page,question,answer,xmin,xmax,ymin,ymax)
          VALUES (1,1,1,1,10,20,30,40),(1,1,1,2,10,20,50,60),(1,2,2,1,10,20,30,40),
                 (2,1,1,1,10,20,30,40),(2,2,2,1,10,20,30,40);";
    layout.execute_batch(sql).unwrap();
    project.create(Module::Capture).unwrap();
    let capture = Connection::open(project.database_path(Module::Capture)).unwrap();
    let sql = "INSERT INTO capture_page (src,student,page,copy,timestamp_auto,mse)
          VALUES ('%PROJET/scan.png',1,1,0,5,0.25);
        INSERT INTO capture_zone (zoneid,student,page,copy,type,id_a,id_b,total,black)
          VALUES (1,1,1,0,4,1,1,100,60),(2,1,1,0,4,1,2,100,0);
        INSERT INTO capture_position (zoneid,corner,x,y,type) VALUES
          (1,1,1,3,1),(1,2,2,3,1),(1,3,2,4,1),(1,4,1,4,1),
          (2,1,1,5,1),(2,2,2,5,1),(2,3,2,6,1),(2,4,1,6,1);
        INSERT INTO capture_failed VALUES ('%PROJET/blank.png',5);";
    capture.execute_batch(sql).unwrap();
    (folder, project)
}

fn page(student: i64, page: i64, copy: i64) -> SheetPage {
    SheetPage {
        page: Page { student, page },
        copy,
    }
}

fn ticked(project: &Project, page: SheetPage) -> Vec<(i64, i64)> {
    let boxes = page_boxes(project, page, THRESHOLDS).unwrap().boxes;
    let ticked = boxes.iter().filter(|b| b.ticked);
    ticked.map(|b| (b.question, b.answer)).collect()
}

#[test]
fn shows_the_pages() {
    let (folder, project) = exam();
    let read = read_pages(&project, THRESHOLDS).unwrap();
    assert_eq!(read.pages.len(), 1);
    let first = &read.pages[0];
    assert_eq!(first.page, page(1, 1, 0));
    assert_eq!(first.error, Some(0.25));
    assert_eq!((first.scanned_at, first.corrected_at), (Some(5), None));
    // The first box is at 0.1 of the threshold.
    assert!((first.sensitivity.unwrap() - 8.0).abs() < 1e-9);
    // Nothing of sheet 2 was read.
    assert_eq!(read.missing, [page(1, 2, 0)]);
    assert_eq!(read.unrecognized, [folder.path().join("blank.png")]);
}

#[test]
fn locates_the_boxes_on_the_scan_or_on_the_subject() {
    let (folder, project) = exam();
    let boxes = page_boxes(&project, page(1, 1, 0), THRESHOLDS).unwrap();
    assert_eq!(
        boxes.scan.as_deref(),
        Some(&*folder.path().join("scan.png"))
    );
    let first = &boxes.boxes[0];
    assert_eq!(first.name.as_deref(), Some("first"));
    assert_eq!(first.darkness, Some(0.6));
    assert_eq!(
        first.corners,
        [(1.0, 3.0), (2.0, 3.0), (2.0, 4.0), (1.0, 4.0)]
    );

    fs::remove_file(folder.path().join("scan.png")).unwrap();
    let boxes = page_boxes(&project, page(1, 1, 0), THRESHOLDS).unwrap();
    assert_eq!((boxes.scan, boxes.subject_page), (None, 1));
    assert_eq!(boxes.boxes[0].corners[2], (20.0, 40.0));
    assert!(boxes.boxes[0].ticked);
}

#[test]
fn corrects_a_scanned_page_and_goes_back() {
    let (_folder, project) = exam();
    let first = page(1, 1, 0);
    assert_eq!(ticked(&project, first), [(1, 1)]);
    set_ticked(&project, first, &[(1, 2)]).unwrap();
    assert_eq!(ticked(&project, first), [(1, 2)]);
    let read = read_pages(&project, THRESHOLDS).unwrap();
    assert!(read.pages[0].corrected_at.is_some());

    undo_ticked(&project, first).unwrap();
    assert_eq!(ticked(&project, first), [(1, 1)]);
    let read = read_pages(&project, THRESHOLDS).unwrap();
    assert_eq!(read.pages[0].corrected_at, None);
}

#[test]
fn changes_a_box_and_keeps_the_others() {
    let (_folder, project) = exam();
    let first = page(1, 1, 0);
    let set = |id, ticked| set_box(&project, first, id, ticked, THRESHOLDS).unwrap();
    // The first one was read on the scan.
    set((1, 2), true);
    assert_eq!(ticked(&project, first), [(1, 1), (1, 2)]);
    set((1, 2), true);
    set((1, 1), false);
    assert_eq!(ticked(&project, first), [(1, 2)]);
    let result = set_box(&project, first, (2, 1), true, THRESHOLDS);
    assert!(matches!(result, Err(Error::UnknownBox { .. })));

    // Once everything is as on the scan again, nothing is corrected anymore.
    let corrected = || read_pages(&project, THRESHOLDS).unwrap().pages[0].corrected_at;
    set((1, 1), true);
    assert!(corrected().is_some());
    set((1, 2), false);
    assert_eq!(corrected(), None);
    assert_eq!(ticked(&project, first), [(1, 1)]);
    set((1, 1), true);
    assert_eq!(corrected(), None);

    let missing = page(2, 1, 0);
    set_box(&project, missing, (1, 1), true, THRESHOLDS).unwrap();
    assert_eq!(ticked(&project, missing), [(1, 1)]);
}

#[test]
fn fills_in_a_page_that_was_not_scanned() {
    let (_folder, project) = exam();
    set_ticked(&project, page(2, 1, 0), &[(1, 1)]).unwrap();
    assert_eq!(ticked(&project, page(2, 1, 0)), [(1, 1)]);
    let read = read_pages(&project, THRESHOLDS).unwrap();
    assert_eq!(read.pages.len(), 2);
    assert_eq!(read.pages[1].error, None);
    assert_eq!(read.missing, [page(1, 2, 0), page(2, 2, 0)]);

    undo_ticked(&project, page(2, 1, 0)).unwrap();
    assert_eq!(read_pages(&project, THRESHOLDS).unwrap().pages.len(), 1);
}

#[test]
fn refuses_wrong_pages_and_boxes() {
    let (_folder, project) = exam();
    let result = set_ticked(&project, page(1, 1, 0), &[(2, 1)]);
    assert!(matches!(
        result,
        Err(Error::UnknownBox {
            question: 2,
            answer: 1
        })
    ));
    let result = set_ticked(&project, page(3, 1, 0), &[]);
    assert!(matches!(result, Err(Error::NotInSubject(_))));
    // Sheet 2 was photocopied: the original has no answers.
    set_ticked(&project, page(2, 1, 1), &[]).unwrap();
    let result = set_ticked(&project, page(2, 1, 0), &[]);
    assert!(matches!(result, Err(Error::Photocopied(2))));
    assert!(ticked(&project, page(1, 1, 0)) == [(1, 1)]);
}

#[test]
fn shows_nothing_before_the_first_scan() {
    let (folder, project) = exam();
    fs::remove_file(folder.path().join(Path::new("data/capture.sqlite"))).unwrap();
    assert!(read_pages(&project, THRESHOLDS).unwrap().pages.is_empty());
    assert_eq!(ticked(&project, page(1, 1, 0)), []);
    undo_ticked(&project, page(1, 1, 0)).unwrap();
    assert!(!project.database_path(Module::Capture).exists());
}

#[test]
fn finds_the_pages_of_all_the_subjects() {
    let (_folder, project) = exam();
    let (_other, kept) = exam();
    let version = project.versions_directory().join("1");
    fs::create_dir_all(version.join("data")).unwrap();
    fs::write(version.join("options.xml"), "<projetAMC/>").unwrap();
    for (module, tables) in [
        (Module::Layout, &["layout_page", "layout_box"][..]),
        (Module::Capture, &["capture_page", "capture_zone"]),
    ] {
        let db = Connection::open(kept.database_path(module)).unwrap();
        for table in tables {
            let sql = format!("UPDATE {table} SET student=student+10");
            db.execute(&sql, []).unwrap();
        }
        let database = version.join("data").join(format!("{module}.sqlite"));
        kept.copy_database(module, &database).unwrap();
    }

    let read = read_pages(&project, THRESHOLDS).unwrap();
    let pages: Vec<_> = read.pages.iter().map(|read| read.page).collect();
    assert_eq!(pages, [page(11, 1, 0), page(1, 1, 0)]);
    assert_eq!(read.missing, [page(11, 2, 0), page(1, 2, 0)]);
    assert_eq!(read.unrecognized.len(), 2);

    set_box(&project, page(11, 1, 0), (1, 2), true, THRESHOLDS).unwrap();
    assert_eq!(ticked(&project, page(11, 1, 0)), [(1, 1), (1, 2)]);
    assert_eq!(ticked(&project, page(1, 1, 0)), [(1, 1)]);
    undo_ticked(&project, page(11, 1, 0)).unwrap();
    assert_eq!(ticked(&project, page(11, 1, 0)), [(1, 1)]);
    let error = page_boxes(&project, page(21, 1, 0), THRESHOLDS).unwrap_err();
    assert!(matches!(error, Error::NotInSubject(_)), "{error}");
}

#[test]
fn remembers_the_pages_that_were_verified() {
    let (_folder, project) = exam();
    let first = page(1, 1, 0);
    let verify = |page, verified| set_verified(&project, page, verified, THRESHOLDS);
    let verified = |thresholds| read_pages(&project, thresholds).unwrap().pages[0].verified;
    assert!(!verified(THRESHOLDS));
    verify(first, true).unwrap();
    assert!(verified(THRESHOLDS));
    assert_eq!(ticked(&project, first), [(1, 1)]);
    // A box that is corrected later was seen too.
    set_box(&project, first, (1, 2), true, THRESHOLDS).unwrap();
    assert!(verified(THRESHOLDS));
    verify(first, false).unwrap();
    assert!(!verified(THRESHOLDS));

    // Other thresholds or another scan may tick other boxes.
    verify(first, true).unwrap();
    let low = Thresholds {
        low: 0.7,
        ..THRESHOLDS
    };
    assert!(!verified(low));
    let capture = Connection::open(project.database_path(Module::Capture)).unwrap();
    capture
        .execute("UPDATE capture_page SET timestamp_auto=6", [])
        .unwrap();
    assert!(!verified(THRESHOLDS));

    // A page that was filled in by hand, and one that nobody read.
    let missing = page(2, 1, 0);
    let error = verify(missing, true).unwrap_err();
    assert!(matches!(error, Error::NotRead(_)), "{error}");
    set_box(&project, missing, (1, 1), true, THRESHOLDS).unwrap();
    verify(missing, true).unwrap();
    assert!(read_pages(&project, THRESHOLDS).unwrap().pages[1].verified);

    // A damaged file only loses what it had.
    let file = project.data_directory().join("amcv2-verified.sqlite");
    fs::write(
        &file,
        "not a database, but long enough to look like something",
    )
    .unwrap();
    assert!(!verified(THRESHOLDS));
    verify(first, true).unwrap();
    assert!(verified(THRESHOLDS));
}
