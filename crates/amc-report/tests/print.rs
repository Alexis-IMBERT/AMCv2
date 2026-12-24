//! Prints the sheets of a small subject.

use std::{
    collections::BTreeSet,
    fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_report::{
    AnswerSheet, Destination, Error, Language, MailKind, MailState, Mailing, NotSentReason,
    Printed, PrintedSheet, Printing, Security, Server, Settings, Smtp, mails, print, send,
};
use lopdf::{Document, Object, dictionary};
use rusqlite::Connection;
use tempfile::TempDir;

/// Three sheets of three pages. The second page is the answer sheet.
const LAYOUT: &str = "
    INSERT INTO layout_page (student,page,checksum,subjectpage) VALUES
    (1,1,0,1), (1,2,0,2), (1,3,0,3), (2,1,0,4), (2,2,0,5), (2,3,0,6),
    (3,1,0,7), (3,2,0,8), (3,3,0,9);
    INSERT INTO layout_box (student,page,role,question,answer) VALUES
    (1,2,1,1,1), (1,1,2,1,1), (2,2,1,1,1), (3,2,1,1,1);";
const RECEIVERS: &str = "
    INSERT INTO layout_association (student,id,filename) VALUES
    (1,'10','Zoé/A'), (2,'20','zoé/a'), (3,'30','');";
const LIST: &str = "id;name;surname;email;pw
10;Zoé;Élan;zoe@example.org;own
20;Ali;Baba;ali@example.org;
";

struct Exam {
    directory: TempDir,
    project: Project,
}

impl Exam {
    fn new(options: &str, layout: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        let options = format!(
            "<project><listeetudiants>%PROJET/list.csv</listeetudiants>\
             <liste_key>id</liste_key>{options}</project>"
        );
        fs::write(path("options.xml"), options).unwrap();
        fs::write(path("list.csv"), LIST).unwrap();
        subject(9).save(path("DOC-sujet.pdf")).unwrap();
        let project = Project::open(directory.path()).unwrap();
        project.create(Module::Layout).unwrap();
        let db = Connection::open(project.database_path(Module::Layout)).unwrap();
        db.execute_batch(LAYOUT).unwrap();
        db.execute_batch(layout).unwrap();
        Self { directory, project }
    }

    fn folder(&self) -> PathBuf {
        self.directory.path().join("printed")
    }

    fn printing(&self) -> Printing {
        let folder = Destination::Folder {
            path: self.folder(),
            replace: false,
        };
        Printing::from_project(&self.project, folder, Language::English)
    }

    fn print(&self, printing: &Printing) -> Printed {
        print(&self.project, printing, |_| ControlFlow::Continue(())).unwrap()
    }

    fn registered(&self) -> Vec<(i64, String)> {
        let db = Connection::open(self.project.database_path(Module::Report)).unwrap();
        let mut statement = db
            .prepare("SELECT student,file FROM report_student WHERE type=3 ORDER BY student")
            .unwrap();
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
        rows.unwrap().map(Result::unwrap).collect()
    }
}

/// PDF file whose pages have different widths. The first ones have a field of
/// a form and a link to the last one.
fn subject(count: i64) -> Document {
    let mut document = Document::with_version("1.5");
    let root = document.new_object_id();
    let pages: Vec<_> = (0..count).map(|_| document.new_object_id()).collect();
    let mut fields = Vec::new();
    for (page, number) in pages.iter().zip(1..) {
        let field = document.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn",
            "T" => Object::string_literal(format!("box {number}")), "P" => *page,
        });
        fields.push(field.into());
        let link = dictionary! {
            "Type" => "Annot", "Subtype" => "Link",
            "Dest" => vec![pages[pages.len() - 1].into(), "Fit".into()],
        };
        let content = dictionary! {
            "Type" => "Page", "Parent" => root,
            "MediaBox" => vec![0.into(), 0.into(), (100 + number).into(), 100.into()],
            "Annots" => vec![field.into(), link.into()],
        };
        document.objects.insert(*page, content.into());
    }
    let kids: Vec<Object> = pages.into_iter().map(Into::into).collect();
    let tree = dictionary! {
        "Type" => "Pages", "Kids" => kids, "Count" => count, "Rotate" => 90,
    };
    document.objects.insert(root, tree.into());
    let catalog = document.add_object(dictionary! {
        "Type" => "Catalog", "Pages" => root,
        "ViewerPreferences" => dictionary! { "PrintScaling" => "None" },
        "AcroForm" => dictionary! { "Fields" => fields, "NeedAppearances" => true },
    });
    document.trailer.set("Root", catalog);
    document
}

/// Numbers of the pages in the subject.
fn pages(document: &Document) -> Vec<i64> {
    let page = |id| {
        let page = document.get_dictionary(id).unwrap();
        assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 90);
        let size = page.get(b"MediaBox").unwrap().as_array().unwrap();
        size[2].as_i64().unwrap() - 100
    };
    document.page_iter().map(page).collect()
}

fn pages_of(file: &Path) -> Vec<i64> {
    pages(&Document::load(file).unwrap())
}

fn names_of(printed: &Printed) -> Vec<String> {
    let files = printed.sheets.iter().flat_map(|sheet| &sheet.files);
    let names = files.map(|file| file.file_name().unwrap().to_string_lossy().into_owned());
    names.collect()
}

#[test]
fn writes_a_file_for_each_sheet() {
    let exam = Exam::new("<code_examen>Exam: 1</code_examen>", "");
    let mut printing = exam.printing();
    printing.sheets = Some(BTreeSet::from([3, 1]));
    let printed = exam.print(&printing);
    assert_eq!(printed.stopped, None);
    assert_eq!(names_of(&printed), ["Exam_ 1-0001.pdf", "Exam_ 1-0003.pdf"]);
    let files = &printed.sheets[1].files;
    let document = Document::load(&files[0]).unwrap();
    assert_eq!(pages(&document), [7, 8, 9]);
    // Nothing is left of the other sheets.
    let widgets = document.objects.values().filter(|object| {
        let object = object.as_dict();
        object.is_ok_and(|object| object.has(b"FT"))
    });
    assert_eq!(widgets.count(), 3);
    let catalog = document.catalog().unwrap();
    let form = catalog.get(b"AcroForm").unwrap().as_dict().unwrap();
    assert_eq!(form.get(b"Fields").unwrap().as_array().unwrap().len(), 3);
    assert!(catalog.has(b"ViewerPreferences"));

    let registered = exam.registered();
    assert_eq!(registered.len(), 2);
    assert_eq!(registered[1], (3, files[0].to_string_lossy().into_owned()));
    let layout = Connection::open(exam.project.database_path(Module::Layout)).unwrap();
    let sql = "SELECT value>0 FROM layout_variables WHERE name='print_timestamp'";
    assert!(
        layout
            .query_row(sql, [], |row| row.get::<_, bool>(0))
            .unwrap()
    );
}

#[test]
fn moves_the_answer_sheets() {
    let exam = Exam::new("", "");
    let mut printing = exam.printing();
    printing.sheets = Some(BTreeSet::from([2]));
    printing.answer_sheet = AnswerSheet::Separate;
    let printed = exam.print(&printing);
    let expected = [
        "sheet-0002-0S.pdf",
        "sheet-0002-1A.pdf",
        "sheet-0002-2S.pdf",
    ];
    assert_eq!(names_of(&printed), expected);
    let read: Vec<_> = printed.sheets[0]
        .files
        .iter()
        .map(|f| pages_of(f))
        .collect();
    assert_eq!(read, [[4], [5], [6]]);
    // A part of the sheet must not be sent to the student.
    assert_eq!(exam.registered(), []);

    printing.answer_sheet = AnswerSheet::First;
    let printed = exam.print(&printing);
    assert_eq!(pages_of(&printed.sheets[0].files[0]), [5, 6, 4]);
    assert_eq!(exam.registered().len(), 1);
}

#[test]
fn makes_files_for_given_students() {
    let options = "<pdf_password_use>1</pdf_password_use><pdf_password>secret</pdf_password>\
                   <pdf_password_key>pw</pdf_password_key>";
    let exam = Exam::new(options, RECEIVERS);
    let printed = exam.print(&exam.printing());
    // Two students cannot have the same file.
    let expected = ["Zoé_A.pdf", "zoé_a-0002.pdf", "sheet-0003.pdf"];
    assert_eq!(names_of(&printed), expected);
    let file = &printed.sheets[0].files[0];
    for (password, valid) in [("secret", true), ("own", true), ("other", false)] {
        let document = Document::load_with_password(file, password);
        assert_eq!(document.is_ok(), valid, "{password}");
    }
    let document = Document::load_with_password(file, "own").unwrap();
    assert_eq!(pages(&document), [1, 2, 3]);

    // They can now be sent.
    let settings = Settings::from_project(&exam.project).unwrap();
    let mailing = Mailing::from_project(&exam.project, MailKind::Subject, Language::English);
    let mailing = Mailing {
        text: "Hello %(name)".into(),
        ..mailing
    };
    let ready = mails(&exam.project, &settings, &mailing, None).unwrap();
    let mails_ready: Vec<_> = ready
        .mails
        .iter()
        .map(|mail| (mail.student, &mail.file))
        .collect();
    assert_eq!(mails_ready[0], (1, file));
    assert_eq!(mails_ready.len(), 2);
    assert_eq!(ready.mails[0].text, "Hello Zoé");
    assert_eq!(ready.mails[0].subject, "Exam question");
    assert_eq!(ready.not_sent[0].reason, NotSentReason::UnknownStudent);
    // Other files than PDF documents are not sent.
    fs::write(file, "secret").unwrap();
    let ready = mails(&exam.project, &settings, &mailing, None).unwrap();
    assert_eq!(ready.not_sent[0].reason, NotSentReason::NotPrinted);
}

/// Two exams that are printed to the same folder.
#[test]
fn does_not_mix_two_exams() {
    let (a, b) = (Exam::new("", RECEIVERS), Exam::new("", RECEIVERS));
    let mut other = subject(9);
    other.version = "1.6".into();
    other
        .save(b.directory.path().join("DOC-sujet.pdf"))
        .unwrap();
    let printed = a.print(&a.printing());
    let mut printing = b.printing();
    let mut print_b = |replace| {
        let path = a.folder();
        printing.destination = Destination::Folder { path, replace };
        print(&b.project, &printing, |_| ControlFlow::Continue(()))
    };
    let file = &printed.sheets[0].files[0];
    let content = fs::read(file).unwrap();
    assert!(matches!(print_b(false), Err(Error::OtherFile(_))));
    assert_eq!(fs::read(file).unwrap(), content);
    // The same exam can be printed again.
    a.print(&a.printing());

    let settings = Settings::from_project(&a.project).unwrap();
    let mut mailing = Mailing::from_project(&a.project, MailKind::Subject, Language::English);
    mailing.outdated = true;
    let ready = || mails(&a.project, &settings, &mailing, None).unwrap();
    assert_eq!(ready().mails.len(), 2);
    print_b(true).unwrap();
    // This happens in the same second.
    assert_eq!(ready().mails, []);
    assert_eq!(ready().not_sent[0].reason, NotSentReason::Replaced);

    // Only the date is known for the files that AMC printed.
    fs::remove_file(a.directory.path().join("data/amcv2-printed.sqlite")).unwrap();
    let touch = |seconds| {
        let time = std::time::SystemTime::now() + std::time::Duration::from_secs(seconds);
        let file = fs::File::options().write(true).open(file).unwrap();
        file.set_modified(time).unwrap();
    };
    touch(0);
    let change = "UPDATE report_student SET timestamp=timestamp+5";
    let report = Connection::open(a.project.database_path(Module::Report)).unwrap();
    report.execute(change, []).unwrap();
    assert_eq!(ready().mails.len(), 2);
    touch(100);
    assert_eq!(ready().mails.len(), 1);
    assert_eq!(ready().not_sent[0].reason, NotSentReason::Replaced);
}

/// The file is replaced after the preview.
#[test]
fn does_not_send_a_file_that_changed() {
    let exam = Exam::new("", RECEIVERS);
    let printed = exam.print(&exam.printing());
    let settings = Settings::from_project(&exam.project).unwrap();
    let mut mailing = Mailing::from_project(&exam.project, MailKind::Subject, Language::English);
    mailing.sender = "prof@example.org".into();
    let ready = mails(&exam.project, &settings, &mailing, None).unwrap();
    fs::write(&printed.sheets[0].files[0], "%PDF-other").unwrap();
    // This server only says hello: an email would fail.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader, Write};
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(stream.try_clone().unwrap()).lines();
        stream.write_all(b"220 test\r\n").unwrap();
        for _ in lines.map_while(Result::ok) {
            stream.write_all(b"250 ok\r\n").unwrap();
        }
    });
    let server = Server::Smtp(Smtp {
        host: "127.0.0.1".into(),
        port: Some(port),
        security: Security::None,
        user: None,
    });
    let result = send(&exam.project, &mailing, &server, ready, |_| {
        ControlFlow::Continue(())
    })
    .unwrap();
    assert!(result.stopped.is_some());
    assert!(
        result
            .mails
            .iter()
            .all(|mail| mail.state == MailState::Ready)
    );
}

/// The file of a sheet cannot have the name of a part of another one.
#[test]
fn separates_the_parts_and_the_sheets() {
    let names = "INSERT INTO layout_association (student,id,filename) VALUES
        (1,'10','A'), (2,'20','A-0S');";
    let exam = Exam::new("", names);
    let mut printing = exam.printing();
    let printed = exam.print(&printing);
    assert_eq!(
        names_of(&printed),
        ["A.pdf", "A-0S-0002.pdf", "sheet-0003.pdf"]
    );
    printing.answer_sheet = AnswerSheet::Separate;
    // The parts can be printed again too, even without
    // their records, which a new preparation erases.
    for _ in 0..2 {
        assert_eq!(exam.print(&printing).sheets.len(), 3);
        let report = Connection::open(exam.project.database_path(Module::Report)).unwrap();
        report.execute("DELETE FROM report_student", []).unwrap();
    }
    let part = exam.folder().join("A-0S.pdf");
    fs::write(&part, "written by the teacher").unwrap();
    let error = print(&exam.project, &printing, |_| ControlFlow::Continue(())).unwrap_err();
    assert!(matches!(error, Error::OtherFile(file) if file == part));
}

#[test]
fn refuses_what_cannot_be_printed() {
    let exam = Exam::new("", "");
    let mut printing = exam.printing();
    let mut print = |change: fn(&mut Printing)| {
        change(&mut printing);
        print(&exam.project, &printing, |_| ControlFlow::Continue(())).unwrap_err()
    };
    let error = print(|printing| printing.sheets = Some(BTreeSet::from([1, 4])));
    assert!(matches!(error, Error::UnknownSheet(4)));
    let error = print(|printing| {
        printing.sheets = None;
        printing.destination = Destination::Command("lpr".into());
    });
    assert!(matches!(error, Error::InvalidCommand(_)));
    subject(8)
        .save(exam.directory.path().join("DOC-sujet.pdf"))
        .unwrap();
    assert!(matches!(print(|_| {}), Error::OtherSubject(_)));
    assert!(!exam.folder().exists());

    let sheet = Mailing::from_project(&exam.project, MailKind::Subject, Language::French);
    let settings = Settings::from_project(&exam.project).unwrap();
    let result = mails(&exam.project, &settings, &sheet, None);
    assert!(matches!(result, Err(Error::NoReceivers)));
}

#[cfg(unix)]
#[test]
fn prints_with_a_program() {
    use std::os::unix::fs::PermissionsExt;

    let exam = Exam::new("", "");
    let program = exam.directory.path().join("my printer");
    let script = "#!/bin/sh\n[ $2 = 0003 ] && echo broken >&2 && exit 1\ncp \"$1\" \"$0-$2.pdf\"\n";
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let mut printing = exam.printing();
    printing.destination = Destination::Command(format!("'{}' %f %e", program.display()));
    let printed = exam.print(&printing);
    assert_eq!(printed.sheets.len(), 2);
    assert_eq!(
        pages_of(&exam.directory.path().join("my printer-0002.pdf")),
        [4, 5, 6]
    );
    let stopped = printed.stopped.unwrap();
    assert_eq!(stopped.student, 3);
    assert!(stopped.reason.contains("broken"), "{}", stopped.reason);
}

#[test]
fn takes_the_printer_and_its_options_from_the_same_place() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| fs::write(folder.path().join(name), text).unwrap();
    write(
        "options.xml",
        "<p><options_impression><print_answersheet>first</print_answersheet></options_impression></p>",
    );
    write(
        "cf.default.xml",
        "<c><imprimante>laser</imprimante><options_impression><print_answersheet>split</print_answersheet>
         <printer><laser><sides>one-sided</sides><media>A4</media></laser></printer></options_impression></c>",
    );
    let project = amc_project::Project::open(folder.path()).unwrap();
    assert_eq!(amc_report::preferred_printer(&project), None);
    let preferences = amc_project::Preferences::in_folder(folder.path(), None).unwrap();
    let project = project.with_preferences(preferences.unwrap());
    let options = |media: &str| {
        let mut options = vec![("sides".to_owned(), "one-sided".to_owned())];
        // The other options are those of CUPS.
        if !cfg!(windows) {
            options.push(("media".to_owned(), media.to_owned()));
        }
        options
    };
    let printer = Some(("laser".to_owned(), options("A4")));
    assert_eq!(amc_report::preferred_printer(&project), printer);

    // The preferences do not name a printer. The project cannot choose a file.
    write(
        "options.xml",
        "<p><imprimante>old</imprimante><options_impression><output-file>/tmp/a</output-file>
         <printer><old><sides>one-sided</sides><media>A3</media><output-file>/tmp/b</output-file></old>
         </printer></options_impression></p>",
    );
    write(
        "cf.default.xml",
        "<c><options_impression><printer><old><media>A4</media></old></printer>
         </options_impression></c>",
    );
    let project = amc_project::Project::open(folder.path()).unwrap();
    let preferences = amc_project::Preferences::in_folder(folder.path(), None).unwrap();
    let project = project.with_preferences(preferences.unwrap());
    let printer = Some(("old".to_owned(), options("A3")));
    assert_eq!(amc_report::preferred_printer(&project), printer);
}

#[test]
fn stops_when_asked() {
    let exam = Exam::new("", "");
    let stop = |sheet: &PrintedSheet| match sheet.student {
        2 => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    };
    let printed = print(&exam.project, &exam.printing(), stop).unwrap();
    assert_eq!((printed.sheets.len(), printed.stopped), (2, None));
    assert_eq!(fs::read_dir(exam.folder()).unwrap().count(), 2);
}

/// Subject with one sheet, whose pages have a square near the first corner.
#[cfg(windows)]
fn subject_with_squares(sizes: &[(i64, i64)]) -> Document {
    let mut document = Document::with_version("1.5");
    let root = document.new_object_id();
    let mut kids: Vec<Object> = Vec::new();
    for (width, height) in sizes {
        let square = format!("30 {} 20 20 re 500 40 30 30 re f", height - 50);
        let content = lopdf::Stream::new(dictionary! {}, square.into_bytes());
        let content = document.add_object(content);
        let page = document.add_object(dictionary! {
            "Type" => "Page", "Parent" => root, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), (*width).into(), (*height).into()],
        });
        kids.push(page.into());
    }
    let count = sizes.len() as i64;
    let tree = dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count };
    document.objects.insert(root, tree.into());
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    document.trailer.set("Root", catalog);
    document
}

/// Prints with the printer of Windows that makes PDF files.
#[cfg(windows)]
#[test]
fn prints_at_the_real_size_on_windows() {
    const NAME: &str = "Microsoft Print to PDF";
    let printers = amc_report::printers().unwrap();
    assert!(printers.iter().any(|p| p.name == NAME), "{printers:?}");

    let exam = Exam::new("", "DELETE FROM layout_page WHERE student>1;");
    let source = exam.directory.path().join("DOC-sujet.pdf");
    let file = exam.directory.path().join("é printed.pdf");
    let mut printing = exam.printing();
    let mut print_with = |name: &str, sizes: &[(i64, i64)]| {
        subject_with_squares(sizes).save(&source).unwrap();
        printing.destination = Destination::Printer {
            name: Some(name.into()),
            options: vec![
                ("sides".into(), "one-sided".into()),
                ("output-file".into(), file.to_string_lossy().into_owned()),
            ],
        };
        exam.print(&printing).stopped
    };
    let missing = print_with("no such printer", &[(595, 842); 3]).unwrap();
    assert!(missing.reason.contains("does not exist"), "{missing:?}");
    let large = print_with(NAME, &[(595, 842), (3000, 4000), (595, 842)]).unwrap();
    assert!(
        large.reason.contains("no paper of 1058 x 1411"),
        "{large:?}"
    );
    assert_eq!(
        print_with(NAME, &[(595, 842), (842, 595), (595, 842)]),
        None
    );

    let sizes = amc_omr::pdf_page_sizes(&file).unwrap();
    assert_eq!(sizes.len(), 3);
    // The black pixels are at the same place.
    let limits = |file: &Path, page| {
        let image = amc_omr::draw_pdf_page(file, page, 144.0)
            .unwrap()
            .to_luma8();
        let dark = image
            .enumerate_pixels()
            .filter(|(.., pixel)| pixel.0[0] < 128);
        let (mut x, mut y) = ((u32::MAX, 0), (u32::MAX, 0));
        for (i, j, _) in dark {
            x = (x.0.min(i), x.1.max(i));
            y = (y.0.min(j), y.1.max(j));
        }
        [x.0, x.1, y.0, y.1].map(f64::from)
    };
    for page in [1, 2, 3] {
        let (expected, found) = (limits(&source, page), limits(&file, page));
        let same = expected
            .iter()
            .zip(found)
            .all(|(a, b)| (a - b).abs() <= 4.0);
        assert!(same, "page {page}: {expected:?} {found:?} {sizes:?}");
    }
}
