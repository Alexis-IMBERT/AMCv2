//! Sends emails to a small server on this computer.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    ops::ControlFlow,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use amc_association::{Target, set_association};
use amc_project::{Module, Preferences, Project};
use amc_report::{
    Error, Language, Mail, MailKind, MailState, Mailing, Mails, NotSentReason, Security, Server,
    Settings, Smtp, mails, send, send_test, sent_sheets,
};
use rusqlite::Connection;
use tempfile::TempDir;

/// Six sheets, for the students 1 to 6 of the list. The second one was sent
/// before, and the last one is not associated.
const SCORING: &str = "
    INSERT INTO scoring_variables (name,value) VALUES ('mark_max','20');
    INSERT INTO scoring_mark (student,copy,total,max,mark) VALUES
    (1,0,2,3,13.33333), (2,0,3,3,20), (3,0,0,3,0), (4,0,0,3,0), (5,0,0,3,0), (6,0,0,3,0);";
const ASSOCIATION: &str = "
    INSERT INTO association_association (student,copy,auto) VALUES
    (1,0,'1'), (2,0,'2'), (3,0,'3'), (4,0,'4'), (5,0,'5');";
const CAPTURE: &str =
    "INSERT INTO capture_variables (name,value) VALUES ('annotate_source_change',1000);";
const REPORT: &str = "
    INSERT INTO report_student (type,student,copy,file,timestamp,mail_status) VALUES
    (1,1,0,'1.pdf',2000,0), (1,2,0,'2.pdf',2000,1), (1,3,0,'3.pdf',2000,0),
    (1,4,0,'4.pdf',2000,0), (1,5,0,'5.pdf',2000,100), (1,6,0,'6.pdf',2000,0);";
const LIST: &str = "id;name;surname;email
1;Zoé;Élan;zoe@example.org
2;Ali;Baba;ali@example.org
3;Bob;Dupont;
4;Eve;Dupont;eve
5;Léa;Dupont;\"Léa <lea@example.org>, parent@example.org\"
6;Tom;Dupont;tom@example.org
";
const OPTIONS: &str = "<project>
    <listeetudiants>%PROJET/students.csv</listeetudiants>
    <liste_key>id</liste_key>
    <nom_examen>Exam</nom_examen>
    <annotatedemail>
        <email_subject>%n: %s/%m</email_subject>
        <email_text>Hello %(name),\nyou have %S.</email_text>
        <email_attachment>%PROJET/notes.txt</email_attachment>
    </annotatedemail>
</project>";

/// Changes the time of a file.
fn touch(path: &Path, seconds: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    let time = std::time::UNIX_EPOCH + Duration::from_secs(seconds);
    file.set_modified(time).unwrap();
}

struct Exam {
    directory: TempDir,
    project: Project,
    settings: Settings,
    mailing: Mailing,
}

impl Exam {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        fs::write(path("options.xml"), OPTIONS).unwrap();
        fs::write(path("students.csv"), LIST).unwrap();
        fs::write(path("notes.txt"), "Notes").unwrap();
        fs::create_dir_all(path("cr/corrections/pdf")).unwrap();
        for sheet in 1..=6 {
            let file = path(&format!("cr/corrections/pdf/{sheet}.pdf"));
            fs::write(file, format!("sheet {sheet}")).unwrap();
        }
        let project = Project::open(directory.path()).unwrap();
        for (module, sql) in [
            (Module::Layout, ""),
            (Module::Capture, CAPTURE),
            (Module::Scoring, SCORING),
            (Module::Association, ASSOCIATION),
            (Module::Report, REPORT),
        ] {
            project.create(module).unwrap();
            let db = Connection::open(project.database_path(module)).unwrap();
            db.execute_batch(sql).unwrap();
        }
        // Everything is older than the annotated sheets.
        for name in ["options.xml", "students.csv", "data/association.sqlite"] {
            touch(&path(name), 1000);
        }
        let mut mailing = Mailing::from_project(&project, MailKind::Annotated, Language::English);
        mailing.sender = "Prof <prof@example.org>".into();
        Self {
            settings: Settings::from_project(&project).unwrap(),
            mailing,
            directory,
            project,
        }
    }

    fn mails(&self) -> Mails {
        mails(&self.project, &self.settings, &self.mailing, None).unwrap()
    }

    fn send(&self, server: &Server) -> Result<Mails, Error> {
        send(&self.project, &self.mailing, server, self.mails(), |_| {
            ControlFlow::Continue(())
        })
    }

    fn report(&self) -> Connection {
        Connection::open(self.project.database_path(Module::Report)).unwrap()
    }

    fn statuses(&self) -> Vec<i64> {
        let db = self.report();
        let mut statement = db
            .prepare("SELECT mail_status FROM report_student ORDER BY student")
            .unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }
}

/// What a server received: commands, then the text of the emails.
type Received = Arc<Mutex<Vec<String>>>;

/// Refuses the address `refused`, and stops after some emails.
fn server(refused: &'static str, count: usize) -> (Server, Received) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let received = Received::default();
    let log = received.clone();
    std::thread::spawn(move || {
        let mut left = count;
        while left > 0 {
            let Ok((stream, _)) = listener.accept() else {
                return;
            };
            talk(stream, refused, &log, &mut left);
        }
    });
    let smtp = Smtp {
        host: "127.0.0.1".into(),
        port: Some(port),
        security: Security::None,
        user: Some(("me".into(), "secret".into())),
    };
    (Server::Smtp(smtp), received)
}

fn talk(stream: TcpStream, refused: &str, log: &Received, left: &mut usize) -> Option<()> {
    let mut output = stream.try_clone().ok()?;
    let mut lines = BufReader::new(stream).lines();
    let mut answer = |text: &str| output.write_all(format!("{text}\r\n").as_bytes()).ok();
    answer("220 test")?;
    while let Some(Ok(line)) = lines.next() {
        log.lock().unwrap().push(line.clone());
        let word = line.split([' ', ':']).next().unwrap_or_default();
        match word {
            "EHLO" => answer("250-test\r\n250-8BITMIME\r\n250 AUTH PLAIN")?,
            // The user "me", with the password "secret".
            "AUTH" if !line.ends_with("AG1lAHNlY3JldA==") => answer("535 wrong password")?,
            "AUTH" => answer("235 ok")?,
            "RCPT" if line.contains(refused) => answer("550 unknown\r\n")?,
            "DATA" => {
                answer("354 go")?;
                let text = lines.by_ref().map_while(Result::ok);
                let text: Vec<_> = text.take_while(|line| line != ".").collect();
                log.lock().unwrap().push(text.join("\n"));
                answer("250 ok")?;
                *left -= 1;
                if *left == 0 {
                    return None;
                }
            }
            "QUIT" => {
                answer("221 bye")?;
                return None;
            }
            _ => answer("250 ok")?,
        }
    }
    None
}

fn sheets(mails: &[Mail]) -> Vec<i64> {
    mails.iter().map(|mail| mail.student).collect()
}

#[test]
fn prepares_the_emails() {
    let mut exam = Exam::new();
    let mails = exam.mails();
    assert_eq!(mails.column, "email");
    assert_eq!(sheets(&mails.mails), [5, 1]);
    let mail = &mails.mails[1];
    assert_eq!(mail.to, "zoe@example.org");
    assert_eq!(mail.subject, "Exam: 13.33/20");
    assert_eq!(mail.text, "Hello Zoé,\nyou have 2.");
    assert_eq!(mail.state, MailState::Ready);
    let mut reasons: Vec<_> = mails
        .not_sent
        .iter()
        .map(|n| (n.student, &n.reason))
        .collect();
    reasons.sort_by_key(|(student, _)| *student);
    let invalid = NotSentReason::InvalidAddress {
        address: "eve".into(),
    };
    let expected = [
        (2, &NotSentReason::AlreadySent),
        (3, &NotSentReason::NoAddress),
        (4, &invalid),
        (6, &NotSentReason::UnknownStudent),
    ];
    assert_eq!(reasons, expected);
    assert_eq!(exam.statuses(), [0, 1, 0, 0, 100, 0]);

    exam.mailing.again = true;
    assert_eq!(sheets(&exam.mails().mails), [2, 5, 1]);
    exam.mailing.column = Some("phone".into());
    let result = amc_report::mails(&exam.project, &exam.settings, &exam.mailing, None);
    assert!(matches!(result, Err(Error::Association(_))));
}

#[test]
fn leaves_out_the_files_that_can_be_wrong() {
    let mut exam = Exam::new();
    // The file of another folder, a missing file and an old one.
    let secret = exam.directory.path().join("secret.pdf");
    fs::write(&secret, "secret").unwrap();
    let change = "UPDATE report_student SET file='../../../secret.pdf' WHERE student=1";
    exam.report().execute(change, []).unwrap();
    fs::remove_file(exam.directory.path().join("cr/corrections/pdf/5.pdf")).unwrap();
    let change = "UPDATE report_student SET timestamp=10,mail_status=0 WHERE student=2";
    exam.report().execute(change, []).unwrap();
    let mails = exam.mails();
    assert_eq!(mails.mails, []);
    let reason = |student| {
        let mut not_sent = mails.not_sent.iter();
        let found = not_sent.find(|sheet| sheet.student == student);
        found.unwrap().reason.clone()
    };
    assert_eq!(reason(1), NotSentReason::NotAnnotated);
    assert_eq!(reason(5), NotSentReason::NotAnnotated);
    assert_eq!(reason(2), NotSentReason::Outdated);
    exam.mailing.outdated = true;
    assert_eq!(sheets(&exam.mails().mails), [2]);

    fs::remove_file(exam.directory.path().join("notes.txt")).unwrap();
    let result = amc_report::mails(&exam.project, &exam.settings, &exam.mailing, None);
    assert!(matches!(result, Err(Error::MissingAttachment(_))));
}

#[test]
fn leaves_out_the_sheets_annotated_before_a_change() {
    let exam = Exam::new();
    let outdated = |exam: &Exam| {
        let not_sent = exam.mails().not_sent;
        let outdated = not_sent
            .iter()
            .filter(|n| n.reason == NotSentReason::Outdated);
        outdated.count()
    };
    assert_eq!(outdated(&exam), 0);
    for name in ["options.xml", "students.csv", "data/association.sqlite"] {
        let path = exam.directory.path().join(name);
        // The change can come after the annotation in the same second.
        for (time, count) in [(1999, 0), (2000, 2), (1000, 0)] {
            touch(&path, time);
            assert_eq!(outdated(&exam), count, "{name} {time}");
        }
    }

    // A file included by the topics counts too.
    let path = |name: &str| exam.directory.path().join(name);
    fs::write(path("topics.yml"), "include: levels.yml").unwrap();
    fs::write(path("levels.yml"), "topics: []").unwrap();
    touch(&path("topics.yml"), 1000);
    for (time, count) in [(2000, 2), (1000, 0)] {
        touch(&path("levels.yml"), time);
        assert_eq!(outdated(&exam), count, "topics {time}");
    }

    // The sheet of a student is given to another one by hand.
    let sql = "INSERT INTO capture_page (student,page,copy) VALUES (1,1,0)";
    let capture = Connection::open(exam.project.database_path(Module::Capture)).unwrap();
    capture.execute(sql, []).unwrap();
    let target = Target::Student("6".into());
    set_association(&exam.project, &exam.settings.students, (1, 0), &target).unwrap();
    touch(&exam.project.database_path(Module::Association), 1000);
    let mails = exam.mails();
    assert_eq!(mails.mails, []);
    let sheet = mails.not_sent.iter().find(|sheet| sheet.student == 1);
    assert_eq!(sheet.unwrap().reason, NotSentReason::Outdated);
}

#[test]
fn stops_if_the_sheets_are_annotated_again() {
    let exam = Exam::new();
    let change = |_: &Mail| {
        let change = "UPDATE report_student SET timestamp=3000 WHERE student=1";
        exam.report().execute(change, []).unwrap();
        ControlFlow::Continue(())
    };
    let (server, received) = server("nobody", usize::MAX);
    let mails = exam.mails();
    let result = send(&exam.project, &exam.mailing, &server, mails, change).unwrap();
    assert!(result.stopped.is_some());
    // The first email was sent before the change, and the other one was not.
    assert_eq!(result.mails[0].state, MailState::Sent);
    assert_eq!(result.mails[1].state, MailState::Ready);
    assert_eq!(exam.statuses(), [0, 1, 0, 0, 1, 0]);
    let received = received.lock().unwrap();
    let sent = received.iter().filter(|line| line.starts_with("MAIL"));
    assert_eq!(sent.count(), 1);
}

#[test]
fn sends_the_emails() {
    let mut exam = Exam::new();
    exam.mailing.cc = "cc@example.org".into();
    exam.mailing.bcc = "Hidden <bcc@example.org>".into();
    let (server, received) = server("nobody", usize::MAX);
    let result = exam.send(&server).unwrap();
    assert!(
        result
            .mails
            .iter()
            .all(|mail| mail.state == MailState::Sent)
    );
    assert_eq!(result.stopped, None);
    assert_eq!(exam.statuses(), [1, 1, 0, 0, 1, 0]);
    let received = received.lock().unwrap();
    let recipients = received
        .iter()
        .filter_map(|line| line.strip_prefix("RCPT TO:"));
    let recipients: Vec<_> = recipients.collect();
    let expected = ["lea", "parent", "cc", "bcc", "zoe", "cc", "bcc"];
    assert_eq!(
        recipients,
        expected.map(|name| format!("<{name}@example.org>"))
    );
    let mut texts = received.iter().filter(|text| text.contains("Subject:"));
    let mail = texts.next_back().unwrap();
    for text in [
        "From: Prof <prof@example.org>",
        "To: zoe@example.org",
        "Cc: cc@example.org",
        "Subject: Exam: 13.33/20",
        "X-AMC-Student: 1",
        "filename=\"corrected.pdf\"",
        "filename=\"notes.txt\"",
    ] {
        assert!(mail.contains(text), "{text} is not in {mail}");
    }
    assert!(!mail.contains("bcc@"));
    // They are not sent twice.
    drop(received);
    assert_eq!(exam.mails().mails, []);
}

#[test]
fn stores_what_was_refused() {
    let exam = Exam::new();
    let (server, _) = server("parent", usize::MAX);
    let result = exam.send(&server).unwrap();
    assert!(
        matches!(&result.mails[0].state, MailState::Failed { reason } if reason.contains("unknown"))
    );
    assert_eq!(result.mails[1].state, MailState::Sent);
    assert_eq!(exam.statuses(), [1, 1, 0, 0, 100, 0]);
    let sql = "SELECT mail_message FROM report_student WHERE student=5";
    let message: String = exam.report().query_row(sql, [], |row| row.get(0)).unwrap();
    assert!(message.contains("unknown"), "{message}");
}

#[test]
fn stops_with_the_server() {
    let mut exam = Exam::new();
    exam.mailing.again = true;
    let (server, _) = server("nobody", 1);
    let result = exam.send(&server).unwrap();
    assert!(result.stopped.is_some());
    assert_eq!(result.mails[0].state, MailState::Sent);
    assert!(matches!(result.mails[1].state, MailState::Failed { .. }));
    assert_eq!(result.mails[2].state, MailState::Ready);
    assert_eq!(exam.statuses(), [0, 1, 0, 0, 100, 0]);
}

#[test]
fn sends_nothing_with_wrong_settings() {
    let mut exam = Exam::new();
    let (server, received) = server("nobody", usize::MAX);
    let Server::Smtp(smtp) = &server else {
        unreachable!()
    };
    let with = |change: fn(&mut Smtp)| {
        let mut smtp = smtp.clone();
        change(&mut smtp);
        exam.send(&Server::Smtp(smtp))
    };
    let wrong = with(|smtp| smtp.user = Some(("me".into(), "wrong".into())));
    assert!(matches!(&wrong, Err(Error::Mail(reason)) if reason.contains("wrong password")));
    // This server does not know STARTTLS.
    let result = with(|smtp| smtp.security = Security::StartTls);
    assert!(matches!(result, Err(Error::Mail(_))));
    let result = with(|smtp| smtp.host = "smtp.example.org".into());
    assert!(matches!(result, Err(Error::VisiblePassword)));
    let missing = exam.directory.path().join("sendmail");
    let result = exam.send(&Server::Sendmail(Some(missing)));
    assert!(matches!(result, Err(Error::NoSendmail)));
    exam.mailing.sender = "me".into();
    assert!(matches!(exam.send(&server), Err(Error::InvalidAddress(_))));
    let received = received.lock().unwrap();
    assert!(!received.iter().any(|line| line.starts_with("MAIL")));
    assert_eq!(exam.statuses(), [0, 1, 0, 0, 100, 0]);
}

#[test]
fn has_default_texts() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("options.xml"), "<project/>").unwrap();
    let project = Project::open(directory.path()).unwrap();
    let mailing = Mailing::from_project(&project, MailKind::Annotated, Language::French);
    assert_eq!(mailing.subject, "Résultat de l'examen");
    assert!(!mailing.html && !mailing.again && !mailing.outdated);
    assert_eq!(mailing.delay, Duration::ZERO);
    assert!(!mailing.title.is_empty());
}

#[test]
fn hides_the_password() {
    let (server, _) = server("nobody", 1);
    assert!(!format!("{server:?}").contains("secret"));
}

#[test]
fn tells_why_the_subjects_cannot_be_checked() {
    let mut exam = Exam::new();
    let count = exam.mails().mails.len();
    let file = exam.project.data_directory().join("amcv2-printed.sqlite");
    fs::write(
        file,
        "this is not a database, but it is long enough".repeat(20),
    )
    .unwrap();
    // The annotated sheets do not need it.
    assert_eq!(exam.mails().mails.len(), count);
    let sql = "INSERT INTO layout_association (student,id) VALUES (1,'5');";
    let layout = Connection::open(exam.project.database_path(Module::Layout)).unwrap();
    layout.execute_batch(sql).unwrap();
    let subject = exam.directory.path().join("1.pdf");
    fs::write(&subject, "%PDF-1.5").unwrap();
    let sql = "INSERT INTO report_student (type,student,copy,file,timestamp) VALUES (3,1,0,?,1)";
    let report = exam.report();
    report.execute(sql, [subject.to_str()]).unwrap();
    exam.mailing.kind = MailKind::Subject;
    let result = amc_report::mails(&exam.project, &exam.settings, &exam.mailing, None);
    assert!(matches!(result, Err(Error::Sql(_))), "{result:?}");
}

#[test]
fn uses_the_preferences_but_not_the_server_of_a_project() {
    let folder = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.path().join(name), text).unwrap();
    write(
        "options.xml",
        "<project><email_transport>SMTP</email_transport><email_smtp_host>other</email_smtp_host>
         <email_bcc>other@example.org</email_bcc></project>",
    );
    let project = || Project::open(folder.path()).unwrap();
    let secret = || Some("secret".to_owned());
    let server = Server::from_project(&project(), secret()).unwrap();
    assert!(matches!(server, Server::Sendmail(None)));

    write(
        "cf.default.xml",
        "<c><email_transport>SMTP</email_transport><email_smtp_host>mine</email_smtp_host>
         <email_smtp_ssl>starttls</email_smtp_ssl><email_smtp_user>me</email_smtp_user>
         <email_sender>me@example.org</email_sender><email_delay>1.5</email_delay>
         <df_annotatedemail_email_subject>Result</df_annotatedemail_email_subject></c>",
    );
    let preferences = Preferences::in_folder(folder.path(), None).unwrap();
    let project = project().with_preferences(preferences.unwrap());
    let Server::Smtp(server) = Server::from_project(&project, secret()).unwrap() else {
        panic!("not an SMTP server");
    };
    assert_eq!((server.host.as_str(), server.port), ("mine", None));
    assert_eq!(server.security, Security::StartTls);
    assert_eq!(server.user, Some(("me".to_owned(), "secret".to_owned())));
    let summary = serde_json::json!(Server::Smtp(server).summary());
    let expected = serde_json::json!({
        "transport": "smtp", "host": "mine", "port": 587, "security": "starttls", "user": "me",
        "visible_password": false,
    });
    assert_eq!(summary, expected);
    let error = Server::from_project(&project, None).err();
    assert!(matches!(error, Some(Error::NoPassword)));

    let mailing = Mailing::from_project(&project, MailKind::Annotated, Language::English);
    assert_eq!(mailing.sender, "me@example.org");
    assert_eq!(
        (mailing.bcc.as_str(), mailing.subject.as_str()),
        ("", "Result")
    );
    assert_eq!(mailing.delay, Duration::from_millis(1500));
}

#[test]
fn sends_the_sheets_of_all_the_subjects() {
    let exam = Exam::new();
    let path = |name: &str| exam.directory.path().join(name);
    let kept = path("versions/1");
    fs::create_dir_all(kept.join("data")).unwrap();
    fs::create_dir_all(kept.join("cr/corrections/pdf")).unwrap();
    fs::copy(path("options.xml"), kept.join("options.xml")).unwrap();
    fs::copy(
        path("cr/corrections/pdf/1.pdf"),
        kept.join("cr/corrections/pdf/1.pdf"),
    )
    .unwrap();
    for module in Module::ALL {
        let database = kept.join(format!("data/{module}.sqlite"));
        exam.project.copy_database(module, &database).unwrap();
        for (database, sheet, other) in [
            (database, "WHERE student<>1", "SET student=11"),
            (
                exam.project.database_path(module),
                "WHERE student<>5",
                "SET student=5",
            ),
        ] {
            let db = Connection::open(database).unwrap();
            let tables = match module {
                Module::Capture => {
                    let sql = "INSERT INTO capture_page (student,page,copy) VALUES (0,1,0)";
                    db.execute(sql, []).unwrap();
                    db.execute("UPDATE capture_page SET student=5", []).unwrap();
                    db.execute(&format!("UPDATE capture_page {other}"), [])
                        .unwrap();
                    continue;
                }
                Module::Scoring => "scoring_mark",
                Module::Association => "association_association",
                Module::Report => "report_student",
                Module::Layout => continue,
            };
            db.execute(&format!("DELETE FROM {tables} {sheet}"), [])
                .unwrap();
            db.execute(&format!("UPDATE {tables} {other}"), []).unwrap();
        }
    }
    for folder in [exam.directory.path(), &kept] {
        touch(&folder.join("options.xml"), 1000);
        touch(&folder.join("data/association.sqlite"), 1000);
    }

    let (server, received) = server("nobody", usize::MAX);
    let sent = exam.send(&server).unwrap();
    assert_eq!(sheets(&sent.mails), [11, 5]);
    assert!(sent.mails.iter().all(|mail| mail.state == MailState::Sent));
    assert!(sent.mails[0].file.starts_with(&kept));
    assert!(
        received
            .lock()
            .unwrap()
            .iter()
            .any(|text| text.contains("zoe@example.org"))
    );
    // Each subject knows what was sent.
    assert_eq!(sent_sheets(&exam.project).unwrap(), 2);
    let version = Project::open(&kept).unwrap();
    for project in [&version, &exam.project] {
        let db = Connection::open(project.database_path(Module::Report)).unwrap();
        let sql = "SELECT mail_status FROM report_student";
        assert_eq!(
            db.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap(),
            1
        );
    }
    assert!(exam.mails().mails.is_empty());
}

#[test]
fn stops_when_asked() {
    let exam = Exam::new();
    let (server, _) = server("nobody", usize::MAX);
    let stop = |_: &Mail| ControlFlow::Break(());
    let result = send(&exam.project, &exam.mailing, &server, exam.mails(), stop).unwrap();
    assert!(result.stopped.is_some());
    assert_eq!(result.mails[0].state, MailState::Sent);
    assert_eq!(result.mails[1].state, MailState::Ready);
    // There is nothing to stop after the last one.
    let result = send(&exam.project, &exam.mailing, &server, exam.mails(), stop).unwrap();
    assert_eq!((result.stopped, result.mails.len()), (None, 1));
}

#[test]
fn sends_a_test_to_the_sender_only() {
    let mut exam = Exam::new();
    exam.mailing.cc = "cc@example.org".into();
    exam.mailing.bcc = "bcc@example.org".into();
    let (server, received) = server("nobody", usize::MAX);
    let before = exam.statuses();
    let mails = exam.mails();
    send_test(&exam.mailing, &server, &mails, &mails.mails[1]).unwrap();
    let received = received.lock().unwrap();
    let recipients = received.iter().filter(|line| line.starts_with("RCPT"));
    let recipients: Vec<_> = recipients.collect();
    assert_eq!(recipients, ["RCPT TO:<prof@example.org>"]);
    let mail = received.iter().find(|text| text.contains("Subject:"));
    let mail = mail.unwrap();
    assert!(mail.contains("Subject: Exam: 13.33/20"), "{mail}");
    assert!(!mail.contains("zoe@") && !mail.contains("cc@"), "{mail}");
    assert_eq!(exam.statuses(), before);
}

#[test]
fn tells_that_the_server_is_not_found() {
    let exam = Exam::new();
    // This domain never exists.
    let server = Server::Smtp(Smtp {
        host: "smtp.invalid".into(),
        port: None,
        security: Security::StartTls,
        user: None,
    });
    let mails = exam.mails();
    let error = send_test(&exam.mailing, &server, &mails, &mails.mails[0]).unwrap_err();
    assert!(matches!(error, Error::UnknownHost(_)), "{error}");
}

#[test]
fn leaves_out_the_students_with_several_sheets() {
    let mut exam = Exam::new();
    let capture = Connection::open(exam.project.database_path(Module::Capture)).unwrap();
    let sql = "INSERT INTO capture_page (student,page,copy) VALUES (?,1,0)";
    for sheet in 1..=6 {
        capture.execute(sql, [sheet]).unwrap();
    }
    let association = exam.project.database_path(Module::Association);
    let sql = "UPDATE association_association SET manual='5' WHERE student=1";
    Connection::open(&association)
        .unwrap()
        .execute(sql, [])
        .unwrap();
    touch(&association, 1000);
    let mails = exam.mails();
    assert_eq!(mails.mails, []);
    let several = mails.not_sent.iter();
    let several = several.filter(|sheet| sheet.reason == NotSentReason::SeveralSheets);
    let mut several: Vec<_> = several.map(|sheet| sheet.student).collect();
    several.sort_unstable();
    assert_eq!(several, [1, 5]);

    exam.settings.students.several_sheets = true;
    assert_eq!(exam.mails().mails.len(), 2);
}
