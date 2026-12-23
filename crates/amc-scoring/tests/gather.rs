//! Pages with the code of the student on each one.

use amc_project::{Module, Project};
use amc_scoring::{Error, Gathered, Settings, gather, mark};
use rusqlite::Connection;
use tempfile::TempDir;

/// Pages 1 to 3 of the sheet have a question, and a code of two digits. The
/// last page has neither.
struct Exam {
    directory: TempDir,
    project: Project,
}

impl Exam {
    /// The pages are given with their copy and their code, where `.` is a
    /// digit without tick.
    fn new(pages: &[(i64, i64, &str)]) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let options = "<project><seuil>0.5</seuil></project>";
        std::fs::write(directory.path().join("options.xml"), options).unwrap();
        let project = Project::open(directory.path()).unwrap();
        for module in Module::ALL {
            project.create(module).unwrap();
        }
        let exam = Self { directory, project };
        exam.run(
            Module::Layout,
            "INSERT INTO layout_variables (name,value) VALUES
             ('build:multi','id'), ('build:codedigit','squarebrackets')",
        );
        let mut boxes = String::new();
        let mut titles = String::new();
        let mut questions = String::new();
        for page in 1..=3 {
            titles += &format!("({page},'q{page}'),");
            questions += &format!("(1,{page},1,0),");
            boxes += &format!("(1,{page},1,{page},1,''),");
            for digit in 1..=2 {
                let question = 10 * page + digit;
                titles += &format!("({question},'id*{page}[{digit}]'),");
                questions += &format!("(1,{question},1,1),");
                for answer in 1..=9 {
                    boxes += &format!("(1,{page},1,{question},{answer},'{answer}'),");
                }
            }
        }
        let insert = |table: &str, values: &str| {
            format!(
                "INSERT INTO {table} VALUES {}",
                values.trim_end_matches(',')
            )
        };
        exam.run(
            Module::Layout,
            &insert(
                "layout_box (student,page,role,question,answer,char)",
                &boxes,
            ),
        );
        for (table, values) in [
            ("scoring_title (question,title)", &titles),
            (
                "scoring_question (student,question,type,indicative)",
                &questions,
            ),
        ] {
            exam.run(Module::Scoring, &insert(table, values));
        }
        exam.run(
            Module::Scoring,
            "INSERT INTO scoring_answer (student,question,answer,correct) VALUES (1,1,1,1),
             (1,2,1,1), (1,3,1,1)",
        );
        for question in (1..=3).flat_map(|page| [10 * page + 1, 10 * page + 2]) {
            for answer in 1..=9 {
                let sql = "INSERT INTO scoring_answer (student,question,answer,correct)";
                exam.run(
                    Module::Scoring,
                    &format!("{sql} VALUES (1,{question},{answer},0)"),
                );
            }
        }
        for (page, copy, code) in pages {
            exam.scan(*page, *copy, code);
        }
        exam
    }

    fn run(&self, module: Module, sql: &str) {
        let db = Connection::open(self.project.database_path(module)).unwrap();
        db.execute_batch(sql).unwrap();
    }

    fn scan(&self, page: i64, copy: i64, code: &str) {
        let mut zones = vec![(page, 1, true)];
        // The first digit is the last one of the code.
        for (digit, value) in (1..).zip(code.chars().rev()) {
            let ticked = value.to_digit(10).map(i64::from);
            let boxes = (1..=9).map(|answer| (10 * page + digit, answer, Some(answer) == ticked));
            zones.extend(boxes);
        }
        let mut sql = format!(
            "INSERT INTO capture_page (src,student,page,copy,timestamp_auto)
             VALUES ('{page}-{copy}-{code}',1,{page},{copy},1);"
        );
        for (question, answer, ticked) in zones {
            let black = if ticked { 90 } else { 5 };
            sql += &format!(
                "INSERT INTO capture_zone (student,page,copy,type,id_a,id_b,total,black)
                 VALUES (1,{page},{copy},4,{question},{answer},100,{black});"
            );
        }
        self.run(Module::Capture, &sql);
    }

    fn gather(&self, replace: bool) -> Gathered {
        gather(&self.project, &self.settings(), replace).unwrap()
    }

    fn settings(&self) -> Settings {
        Settings::from_options(self.project.options()).unwrap()
    }

    fn list(&self, module: Module, sql: &str) -> Vec<String> {
        let db = Connection::open(self.project.database_path(module)).unwrap();
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    /// Scans of each page, with the copy that they have now. Their boxes must
    /// follow them.
    fn pages(&self) -> Vec<String> {
        let lost = "SELECT 'lost' FROM capture_zone AS z WHERE NOT EXISTS (SELECT 1 FROM
             capture_page AS p WHERE p.student=z.student AND p.page=z.page AND p.copy=z.copy)";
        assert!(self.list(Module::Capture, lost).is_empty());
        let sql = "SELECT copy||': '||src FROM capture_page ORDER BY copy,page";
        self.list(Module::Capture, sql)
    }
}

#[test]
fn brings_together_the_pages_with_the_same_code() {
    let exam = Exam::new(&[(1, 1, "12"), (3, 2, "34"), (2, 3, "34"), (2, 4, "12")]);
    let result = exam.gather(false);
    assert_eq!(result.moves.len(), 2);
    let expected = ["1: 1-1-12", "1: 2-4-12", "2: 2-3-34", "2: 3-2-34"];
    assert_eq!(exam.pages(), expected);
    let report = mark(&exam.project, &exam.settings()).unwrap();
    assert_eq!(report.sheets, 2);

    // Nothing changes the second time, not even the marks.
    assert_eq!(exam.gather(false), Gathered::default());
    let sql = "SELECT copy||'='||total FROM scoring_mark ORDER BY 1";
    assert_eq!(exam.list(Module::Scoring, sql), ["1=2.0", "2=2.0"]);

    // More scans later.
    exam.scan(1, 5, "34");
    assert_eq!(exam.gather(false).moves[0].to, 2);
    assert_eq!(exam.list(Module::Scoring, sql), [""; 0]);
}

#[test]
fn separates_the_students_that_share_a_copy() {
    // The first two exchange a page, and the page 3 of the copy 1 is unknown.
    let exam = Exam::new(&[
        (1, 1, "12"),
        (2, 1, "34"),
        (3, 1, "5."),
        (1, 2, "34"),
        (2, 2, "12"),
    ]);
    let result = exam.gather(false);
    let unread: Vec<_> = result.unread.iter().map(|p| (p.page, p.copy)).collect();
    assert_eq!(unread, [(3, 1)]);
    let expected = [
        "1: 3-1-5.",
        "2: 1-1-12",
        "2: 2-2-12",
        "3: 1-2-34",
        "3: 2-1-34",
    ];
    assert_eq!(exam.pages(), expected);

    // The number of a sheet that was not photocopied is on its pages.
    let exam = Exam::new(&[(1, 0, "12"), (2, 0, "34")]);
    assert_eq!(exam.gather(false), Gathered::default());
}

#[test]
fn never_deletes_a_page_by_default() {
    let pages = [(1, 1, "12"), (2, 2, "12"), (1, 3, "12"), (2, 4, "34")];
    let exam = Exam::new(&pages);
    let before = exam.pages();
    let result = exam.gather(false);
    assert_eq!(result.duplicates.len(), 1);
    assert_eq!(result.duplicates[0].copies, [1, 3]);
    assert_eq!(exam.pages(), before);

    let result = exam.gather(true);
    assert_eq!(result.duplicates, []);
    assert_eq!(result.deleted[0].copy, 1);
    assert_eq!(exam.pages(), ["1: 1-3-12", "1: 2-2-12", "4: 2-4-34"]);
    let sql = "SELECT ''||overwritten FROM capture_page ORDER BY copy,page";
    assert_eq!(exam.list(Module::Capture, sql), ["1", "0", "0"]);
}

#[test]
fn forgets_what_was_made_from_the_former_sheets() {
    let exam = Exam::new(&[(1, 1, "12"), (2, 2, "12"), (1, 3, "34"), (1, 4, "56")]);
    exam.run(
        Module::Association,
        "INSERT INTO association_association (student,copy,manual,auto) VALUES
         (1,1,NULL,'12'), (1,2,'zoe','12'), (1,3,NULL,'34')",
    );
    exam.run(
        Module::Report,
        "INSERT INTO report_student (type,student,copy,file,timestamp) VALUES
         (1,1,1,'a.pdf',1), (1,1,2,'b.pdf',1), (1,1,3,'c.pdf',1), (4,1,2,'d.pdf',1)",
    );
    let reports = exam.directory.path().join("cr/corrections/pdf");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(reports.join("b.pdf"), "").unwrap();
    assert_eq!(exam.gather(false).former_files, [reports.join("b.pdf")]);
    let sql = "SELECT copy||' '||IFNULL(manual,'')||' '||auto FROM association_association";
    let mut associations = exam.list(Module::Association, sql);
    associations.sort();
    assert_eq!(associations, ["1 zoe 12", "3  34"]);
    let sql = "SELECT file FROM report_student";
    assert_eq!(exam.list(Module::Report, sql), ["c.pdf"]);
}

#[test]
fn never_joins_a_page_without_a_code() {
    // The last page has no place for a code, and was scanned alone.
    let exam = Exam::new(&[(1, 1, "12"), (2, 1, "34"), (4, 2, "")]);
    let result = exam.gather(false);
    assert_eq!(result.moves.len(), 1);
    assert_eq!(exam.pages(), ["1: 1-1-12", "2: 4-2-", "3: 2-1-34"]);
    let pages: Vec<_> = result.without_code.iter().collect();
    assert_eq!((pages.len(), pages[0].page, pages[0].copy), (1, 4, 2));
}

#[test]
fn reports_the_students_that_are_forgotten() {
    // Two students for the code 12, a code that is not complete with 34, and
    // a sheet with two codes.
    let exam = Exam::new(&[
        (1, 1, "12"),
        (2, 2, "12"),
        (1, 3, "34"),
        (2, 3, "5."),
        (3, 4, "34"),
        (1, 5, "67"),
        (2, 5, "89"),
        (1, 6, "21"),
        (2, 7, "21"),
    ]);
    exam.run(
        Module::Association,
        "INSERT INTO association_association (student,copy,manual,auto) VALUES
         (1,1,'zoe',NULL), (1,2,'max',NULL), (1,3,'eva',NULL), (1,5,'tom',NULL),
         (1,6,'ana',NULL), (1,7,'ana',NULL)",
    );
    let result = exam.gather(false);
    let lost = result.lost_associations.iter();
    let lost: Vec<_> = lost.map(|a| (a.copy, a.identifier.as_str())).collect();
    assert_eq!(lost, [(1, "zoe"), (2, "max"), (3, "eva"), (5, "tom")]);
    let sql = "SELECT copy||' '||manual FROM association_association WHERE manual IS NOT NULL";
    assert_eq!(exam.list(Module::Association, sql), ["6 ana"]);
}

#[test]
fn removes_the_image_of_a_replaced_page() {
    let exam = Exam::new(&[(1, 1, "12"), (2, 1, "12"), (1, 2, "12"), (2, 3, "12")]);
    exam.run(
        Module::Capture,
        "UPDATE capture_page SET layout_image='page-'||page||'-'||copy||'.jpg';
         UPDATE capture_page SET layout_image='page-shared.jpg' WHERE page=2",
    );
    let file = |name: &str| exam.project.report_directory().join(name);
    std::fs::create_dir_all(exam.project.report_directory()).unwrap();
    let names = ["page-1-1.jpg", "page-1-2.jpg", "page-shared.jpg"];
    for name in names {
        std::fs::write(file(name), "").unwrap();
    }
    assert_eq!(exam.gather(true).deleted.len(), 2);
    assert_eq!(names.map(|name| file(name).exists()), [false, true, true]);
}

#[test]
fn needs_a_code_on_each_page() {
    let exam = Exam::new(&[(1, 1, "12")]);
    exam.run(Module::Scoring, "DELETE FROM scoring_title");
    let result = gather(&exam.project, &exam.settings(), false);
    assert!(matches!(result, Err(Error::UnknownPageCode)));
    exam.run(
        Module::Layout,
        "DELETE FROM layout_variables WHERE name='build:multi'",
    );
    let result = gather(&exam.project, &exam.settings(), false);
    assert!(matches!(result, Err(Error::NoPageCode)));
}
