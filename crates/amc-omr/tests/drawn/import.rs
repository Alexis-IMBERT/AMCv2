//! Import of files with several pages, on their side, and forms.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_omr::{Error, Grouping, Import, Outcome, Page, Problem, Reading, Settings, import};
use amc_project::{Module, Project};
use image::{
    DynamicImage, GrayImage, Luma,
    imageops::{rotate180, rotate270},
};
use rusqlite::Connection;
use tiff::{
    encoder::{TiffEncoder, colortype::Gray8},
    tags::Tag,
};

use crate::{exam::*, pdf::Writer};

const SIZE: (u32, u32) = (WIDTH, HEIGHT);

fn import_files(exam: &Exam, settings: &Settings, files: &[PathBuf]) -> Import {
    import(&exam.project(), settings, files).unwrap()
}

fn write(exam: &Exam, name: &str, content: &[u8]) -> PathBuf {
    let path = exam.path(name);
    fs::write(&path, content).unwrap();
    path
}

/// TIFF file. Some of its images may be reduced versions of others.
fn tiff(pages: &[(GrayImage, bool)]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = TiffEncoder::new(std::io::Cursor::new(&mut file)).unwrap();
    for (image, reduced) in pages {
        let mut page = encoder
            .new_image::<Gray8>(image.width(), image.height())
            .unwrap();
        page.encoder()
            .write_tag(Tag::NewSubfileType, u32::from(*reduced))
            .unwrap();
        page.write_data(image.as_raw()).unwrap();
    }
    file
}

/// Names of the files in the folder of the scans.
fn copies(exam: &Exam) -> Vec<String> {
    let files = fs::read_dir(exam.path("scans")).unwrap();
    let mut names: Vec<_> = files
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn name(path: &Path) -> &str {
    path.file_name().unwrap().to_str().unwrap()
}

/// Answers that are ticked, for each page.
fn ticked(exam: &Exam) -> Vec<(i64, i64, i64)> {
    let db = exam.database();
    let mut boxes = db
        .prepare(
            "SELECT student,page,id_b FROM capture_zone WHERE type=4 AND black>0.5*total \
             ORDER BY student,page,copy",
        )
        .unwrap();
    let boxes = boxes
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap();
    boxes.collect::<Result<_, _>>().unwrap()
}

#[test]
fn imports_the_images_of_a_pdf_without_changing_them() {
    let exam = Exam::new();
    let pages = [draw(1, 1, 1), draw(1, 2, 2), draw(2, 1, 3), draw(2, 2, 1)];
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&pages[3])
        .unwrap();
    let mut pdf = Writer::new();
    let full = format!("{WIDTH} 0 0 {HEIGHT} 0 0 cm");

    let image = pdf.image(&pages[0]);
    // With a white background and invisible text, as many programs do.
    let content = format!("1 g 0 0 {WIDTH} {HEIGHT} re f q {full} /I{image} Do Q");
    pdf.page(SIZE, "", &content);
    // The image is on its side, and the page is turned to show it upright.
    let image = pdf.image(&rotate270(&pages[1]));
    let content = format!("{HEIGHT} 0 0 {WIDTH} 0 0 cm /I{image} Do");
    pdf.page((HEIGHT, WIDTH), "/Rotate 90", &content);
    // The content of the page turns the image.
    let image = pdf.image(&rotate180(&pages[2]));
    let content = format!("-{WIDTH} 0 0 -{HEIGHT} {WIDTH} {HEIGHT} cm /I{image} Do");
    pdf.page(SIZE, "", &content);
    let image = pdf.encoded_image(SIZE, "/Filter/DCTDecode", &jpeg);
    pdf.page(SIZE, "", &format!("{full} /I{image} Do"));

    let content = pdf.finish();
    let file = write(&exam, "Été.pdf", &content);
    let result = import_files(&exam, &single(), std::slice::from_ref(&file));
    assert!(result.files[0].problems.is_empty(), "{result:?}");
    assert_eq!(
        numbers(&result.readings),
        [(1, 1, 0), (1, 2, 0), (2, 1, 0), (2, 2, 0)]
    );
    assert_eq!(ticked(&exam), [(1, 1, 1), (1, 2, 2), (2, 1, 3), (2, 2, 1)]);
    assert_eq!(
        copies(&exam),
        [
            "1__t_-001.png",
            "1__t_-002.png",
            "1__t_-003.png",
            "1__t_-004.jpg"
        ]
    );
    for (scan, page) in result.files[0].scans.iter().zip(&pages[..3]) {
        let scan = image::open(scan).unwrap();
        assert!(scan == DynamicImage::ImageLuma8(page.clone()));
    }
    assert!(fs::read(&result.files[0].scans[3]).unwrap() == jpeg);
    assert!(fs::read(&file).unwrap() == content);
}

#[test]
fn draws_other_pdf_pages() {
    let exam = Exam::new();
    let page = draw(3, 1, 2);
    let mut pdf = Writer::new();
    // Two halves.
    let half = |y| image::imageops::crop_imm(&page, 0, y, WIDTH, HEIGHT / 2).to_image();
    let (top, bottom) = (pdf.image(&half(0)), pdf.image(&half(HEIGHT / 2)));
    let height = HEIGHT / 2;
    pdf.page(
        SIZE,
        "",
        &format!(
            "q {WIDTH} 0 0 {height} 0 {height} cm /I{top} Do Q \
             q {WIDTH} 0 0 {height} 0 0 cm /I{bottom} Do Q"
        ),
    );
    // A tick drawn over a scan.
    let image = pdf.image(&draw(3, 2, 0));
    let (x, y) = answer_position(3);
    let y = HEIGHT - y - BOX;
    pdf.page(
        SIZE,
        "",
        &format!(
            "q {WIDTH} 0 0 {HEIGHT} 0 0 cm /I{image} Do Q 0 0 0.3 rg {x} {y} {BOX} {BOX} re f"
        ),
    );
    let file = write(&exam, "a.pdf", &pdf.finish());
    let result = import_files(&exam, &single(), &[file]);
    assert_eq!(numbers(&result.readings), [(3, 1, 0), (3, 2, 0)]);
    assert_eq!(ticked(&exam), [(3, 1, 2), (3, 2, 3)]);
    let size = image::image_dimensions(&result.files[0].scans[0]).unwrap();
    assert_eq!(size, (WIDTH * 250 / 72, HEIGHT * 250 / 72));
}

#[test]
fn limits_the_size_of_huge_pages() {
    let exam = Exam::new();
    let mut pdf = Writer::new();
    pdf.page((8000, 6000), "", "0 0 0 rg 100 100 50 50 re f");
    let file = write(&exam, "poster.pdf", &pdf.finish());
    let result = import_files(&exam, &single(), &[file]);
    let (width, height) = image::image_dimensions(&result.files[0].scans[0]).unwrap();
    assert!((39_000_000..=40_000_000).contains(&(width * height)));
}

#[test]
fn imports_all_the_pages_of_a_tiff_file() {
    let exam = Exam::new();
    let small = GrayImage::from_pixel(60, 80, Luma([255]));
    let file = tiff(&[
        (draw(1, 1, 1), false),
        (small, true),
        (rotate270(&draw(1, 2, 2)), false),
    ]);
    let file = write(&exam, "a.tif", &file);
    let result = import_files(&exam, &single(), &[file]);
    assert_eq!(numbers(&result.readings), [(1, 1, 0), (1, 2, 0)]);
    assert_eq!(ticked(&exam), [(1, 1, 1), (1, 2, 2)]);
    assert_eq!(copies(&exam), ["1_a-001.png", "1_a-002.png"]);
}

#[test]
fn turns_copies_and_keeps_previous_ones() {
    let exam = Exam::new();
    let side = exam.path("a.png");
    rotate270(&draw(2, 1, 1)).save(&side).unwrap();
    let down = exam.path("b.png");
    rotate180(&draw(2, 2, 2)).save(&down).unwrap();
    let files = [side.clone(), down.clone(), side.clone()];
    let before = files.clone().map(|file| fs::read(file).unwrap());
    let result = import_files(&exam, &single(), &files);
    assert_eq!(numbers(&result.readings), [(2, 1, 0), (2, 2, 0)]);
    let upright = image::open(&result.files[1].scans[0]).unwrap();
    assert!(upright == DynamicImage::ImageLuma8(draw(2, 2, 2)));

    let result = import_files(&exam, &single(), &files);
    assert_eq!(name(&result.files[0].scans[0]), "1_a_0001.png");
    assert_eq!(
        copies(&exam),
        ["1_a.png", "1_a_0001.png", "2_b.png", "2_b_0001.png"]
    );
    assert!(files.map(|file| fs::read(file).unwrap()) == before);
}

#[test]
fn explains_what_cannot_be_imported() {
    let exam = Exam::new();
    // The second page has an unknown compression.
    let mut tiff = tiff(&[(draw(1, 1, 1), false), (draw(1, 2, 1), false)]);
    let compression = [3, 1, 3, 0, 1, 0, 0, 0];
    let positions = tiff.windows(8).enumerate().filter(|w| w.1 == compression);
    let position = positions.map(|(i, _)| i).max().unwrap();
    tiff[position + 8] = 99;
    let files = [
        write(&exam, "a.tif", &tiff),
        write(&exam, "text.txt", b"not a scan"),
        write(&exam, "wrong.pdf", b"%PDF-1.7 not a PDF"),
        exam.path("missing.png"),
        write(&exam, "empty.pdf", &Writer::new().finish()),
    ];
    let result = import_files(&exam, &single(), &files);
    assert_eq!(numbers(&result.readings), [(1, 1, 0)]);
    let problems: Vec<_> = result
        .files
        .iter()
        .map(|file| file.problems.iter().map(|p| p.page).collect::<Vec<_>>())
        .collect();
    assert_eq!(
        problems,
        [
            vec![Some(2)],
            vec![None],
            vec![None],
            vec![None],
            vec![None]
        ]
    );
    assert_eq!(copies(&exam), ["1_a-001.png"]);
}

#[test]
fn deletes_copies_that_are_not_used() {
    let exam = Exam::new();
    let blank = exam.path("blank.png");
    GrayImage::from_pixel(WIDTH, HEIGHT, Luma([255]))
        .save(&blank)
        .unwrap();
    let mut files = exam.scans(&[(1, 1), (1, 2)]);
    files.push(blank.clone());
    let strict = photocopies(Grouping::Strict);
    let result = import_files(&exam, &strict, &files);
    assert!(matches!(result.readings[2].outcome, Outcome::Failed(_)));
    assert_eq!(copies(&exam), ["1_0.png", "2_1.png"]);

    // Nothing is read: only the page that explains why is kept.
    files[2] = exam.scan("unknown.png", (6, 1), 1);
    let error = import(&exam.project(), &strict, &files).unwrap_err();
    assert!(matches!(error, Error::Grouping(_)), "{error}");
    assert_eq!(copies(&exam), ["1_0.png", "2_1.png", "3_unknown.png"]);
    assert_eq!(exam.failed(), ["%PROJET/scans/3_unknown.png"]);
    // The files given by the user are still there.
    assert!(blank.exists() && files.iter().all(|file| file.exists()));
}

/// Form of the first page of a student, with a name and one ticked answer.
fn form(student: i64, ticked: i64, name: &str) -> Vec<u8> {
    let mut pdf = Writer::new();
    let look = pdf.stream("/Type/XObject/Subtype/Form/BBox[0 0 9 9]", b"");
    let mut fields = String::new();
    for answer in 1..=3 {
        let state = if answer == ticked { "Yes" } else { "Off" };
        let field = pdf.object(format!(
            "<</Type/Annot/Subtype/Widget/Rect[0 0 9 9]/FT/Btn/T({student}:case:a:b:1,{answer})\
             /V/{state}/AS/{state}/AP<</N<</Yes {look} 0 R/Off {look} 0 R>>>>>>"
        ));
        fields.push_str(&format!("{field} 0 R "));
    }
    // The name and the value may be apart from what is shown.
    let parent = pdf.object(format!("<</FT/Tx/T({student}:namefield)/V({name})>>"));
    let field = pdf.object(format!(
        "<</Type/Annot/Subtype/Widget/Rect[0 0 9 9]/Parent {parent} 0 R>>"
    ));
    let other = pdf.object("<</Subtype/Widget/FT/Tx/T(other)/V(1)>>");
    let fields = format!("/Annots[{fields}{field} 0 R {other} 0 R]");
    pdf.page(SIZE, &fields, "");
    pdf.finish()
}

#[test]
fn reads_forms() {
    let exam = Exam::new();
    let files = [
        write(&exam, "a.pdf", &form(1, 2, "Zo\\353")),
        write(&exam, "b.pdf", &form(2, 3, "")),
        // Not in the subject.
        write(&exam, "c.pdf", &form(9, 1, "")),
        // Nothing is ticked: it is read as a scan.
        write(&exam, "d.pdf", &form(3, 0, "")),
    ];
    let result = import_files(&exam, &single(), &files);
    let forms: Vec<_> = result.files.iter().flat_map(|file| &file.form).collect();
    let page = |student| Page { student, page: 1 };
    assert_eq!(forms.len(), 2);
    assert_eq!((forms[0].page, forms[1].page), (page(1), page(2)));
    assert!(!forms[0].replaced);
    assert_eq!(ticked(&exam), [(1, 1, 2), (2, 1, 3)]);
    assert_eq!(result.readings.len(), 2);
    assert!(
        result
            .readings
            .iter()
            .all(|reading| matches!(reading.outcome, Outcome::Failed(_)))
    );
    let names: String = exam
        .database()
        .query_row(
            "SELECT group_concat(image) FROM capture_zone WHERE type=2",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(names, "text:Zoë,text:");

    let result = import_files(&exam, &single(), &files[..1]);
    assert!(result.files[0].form[0].replaced);
    let result = import_files(&exam, &photocopies(Grouping::Strict), &files[..1]);
    assert_eq!(result.files[0].form[0].copy, 1);
}

/// The subject of the exam is kept, and replaced by another one whose sheets
/// start after `last`.
fn replace_subject(exam: &Exam, last: i64) -> Project {
    let kept = exam.path("versions/1");
    fs::create_dir_all(kept.join("data")).unwrap();
    for file in ["options.xml", "data/layout.sqlite"] {
        fs::copy(exam.path(file), kept.join(file)).unwrap();
    }
    let db = Connection::open(exam.path("data/layout.sqlite")).unwrap();
    for table in ["page", "mark", "digit", "box", "zone"] {
        let sql = format!("UPDATE layout_{table} SET student=student+?");
        db.execute(&sql, [last]).unwrap();
    }
    // As in `check_number`.
    let sql = "UPDATE layout_page SET checksum=(student*3+page)%8";
    db.execute(sql, []).unwrap();
    // Its boxes are not at the same place.
    let sql = "UPDATE layout_box SET ymin=ymin+200,ymax=ymax+200";
    db.execute(sql, []).unwrap();
    Project::open(&kept).unwrap()
}

#[test]
fn reads_each_page_with_its_subject() {
    let exam = Exam::new();
    let kept = replace_subject(&exam, 3);
    let blank = exam.path("blank.png");
    GrayImage::from_pixel(WIDTH, HEIGHT, Luma([255]))
        .save(&blank)
        .unwrap();
    let files = [
        exam.scan("a.png", (2, 1), 3),
        exam.scan("b.png", (5, 1), 1),
        blank,
        // In no subject.
        exam.scan("c.png", (9, 1), 1),
        write(&exam, "form.pdf", &form(1, 2, "")),
        write(&exam, "new.pdf", &form(4, 2, "")),
    ];
    let result = import_files(&exam, &single(), &files);
    let read = |reading: &Reading| match &reading.outcome {
        Outcome::Read(read) => Some((reading.kept_subject, read.page.student)),
        Outcome::Failed(_) => None,
    };
    let readings: Vec<_> = result.readings.iter().map(read).collect();
    assert_eq!(readings, [Some((Some(1), 2)), Some((None, 5)), None, None]);
    let forms = result.files.iter().flat_map(|file| &file.form);
    let forms: Vec<_> = forms.map(|p| (p.kept_subject, p.page.student)).collect();
    assert_eq!(forms, [(Some(1), 1), (None, 4)]);

    // The files and the answers are with their subject.
    let scan = &result.files[0].scans[0];
    assert_eq!(*scan, kept.directory().join("scans").join("1_a.png"));
    assert_eq!(result.readings[0].scan, *scan);
    assert!(scan.is_file());
    assert_eq!(copies(&exam), ["2_b.png", "3_blank.png", "4_c.png"]);
    let ticked = |project: &Project| -> Vec<(i64, i64)> {
        let db = project.current(Module::Capture).unwrap();
        let sql = "SELECT student,id_b FROM capture_zone \
                   WHERE type=4 AND black>0.5*total ORDER BY student";
        let mut boxes = db.prepare(sql).unwrap();
        let boxes = boxes.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
        boxes.unwrap().collect::<Result<_, _>>().unwrap()
    };
    assert_eq!(ticked(&kept), [(1, 2), (2, 3)]);
    // Its boxes are lower than what is drawn.
    assert_eq!(ticked(&exam.project()), [(4, 2)]);
}

#[test]
fn does_not_choose_between_two_subjects() {
    let exam = Exam::new();
    // Sheet 3 is in both of them.
    let kept = replace_subject(&exam, 2);
    let files = [
        exam.scan("a.png", (3, 1), 1),
        exam.scan("b.png", (2, 1), 1),
        write(&exam, "c.pdf", &form(3, 1, "")),
    ];
    let result = import_files(&exam, &single(), &files);
    let page = Page {
        student: 3,
        page: 1,
    };
    let expected = Outcome::Failed(Problem::SeveralSubjects { page });
    assert_eq!(result.readings[0].outcome, expected);
    assert_eq!(result.readings[1].kept_subject, Some(1));
    assert_eq!(exam.failed(), ["%PROJET/scans/1_a.png"]);
    assert!(result.files[2].form.is_empty() && result.files[2].problems.len() == 1);
    let db = kept.current(Module::Capture).unwrap();
    let count = "SELECT COUNT(*) FROM capture_page WHERE student=3";
    let count: i64 = db.query_row(count, [], |row| row.get(0)).unwrap();
    assert_eq!(count, 0);
}
