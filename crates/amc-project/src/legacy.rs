//! Reads the XML files that the first versions of AMC used instead of the
//! databases, equivalent to `populate_from_xml` in `AMC::DataModule::*`.
//!
//! Values are stored as text: SQLite converts them to the type of the column.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use roxmltree::{Document, Node};
use rusqlite::{Connection, OptionalExtension, ToSql, params};

use crate::{
    Error, Module, Result,
    database::{create, open},
};

const ZONE_FRAME: i64 = 1;
const ZONE_NAME: i64 = 2;
const ZONE_BOX: i64 = 4;
const POSITION_BOX: i64 = 1;
const POSITION_MEASURE: i64 = 2;
const QUESTION_SIMPLE: i64 = 1;
const QUESTION_MULTIPLE: i64 = 2;
/// The code was read when the marks were computed.
const DIRECT_MARK: i64 = 0;

/// XML files with the content of a database, next to the folder `data`.
pub(crate) fn sources(module: Module, data: &Path) -> Result<Vec<PathBuf>> {
    let Some(project) = data.parent() else {
        return Ok(Vec::new());
    };
    let file = |name: &str| Some(project.join(name)).filter(|path| path.is_file());
    Ok(match module {
        Module::Layout => {
            let mut files = xml_files(&project.join("mep"))?;
            files.extend(file("bareme.xml"));
            files
        }
        Module::Capture => xml_files(&project.join("cr"))?,
        // The marks cannot be used without the scoring.
        Module::Scoring => file("bareme.xml")
            .map(|scoring| [Some(scoring), file("notes.xml")])
            .into_iter()
            .flatten()
            .flatten()
            .collect(),
        Module::Association => file("association.xml").into_iter().collect(),
        Module::Report => Vec::new(),
    })
}

/// In the order of the names, so that the result is always the same.
fn xml_files(directory: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries.map_err(Error::io(directory))?,
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(Error::io(directory))?.path();
        let is_xml = path.extension().is_some_and(|extension| extension == "xml");
        if is_xml && fs::metadata(&path).is_ok_and(|file| file.is_file() && file.len() > 0) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

/// Creates a database from the XML files, which are left as they are.
pub(crate) fn convert(module: Module, path: &Path, files: &[PathBuf]) -> Result<()> {
    let data = path.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(data).map_err(Error::io(data))?;
    // An error must not leave a database without its content.
    let partial = path.with_extension("sqlite.amcv2-partial");
    if partial.exists() {
        fs::remove_file(&partial).map_err(Error::io(&partial))?;
    }
    let result = fill(module, &partial, files).and_then(|()| {
        // AMC may have made it in the meantime.
        if path.exists() {
            return Err(Error::Exists(path.to_owned()));
        }
        fs::rename(&partial, path).map_err(Error::io(path))
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

fn fill(module: Module, path: &Path, files: &[PathBuf]) -> Result<()> {
    create(module, path)?;
    let mut connection = open(module, path, true)?;
    let db = connection.transaction().map_err(Error::sql(module))?;
    for file in files {
        let bytes = fs::read(file).map_err(Error::io(file))?;
        let text = String::from_utf8(bytes)
            // Otherwise, it can only be in the encoding of the time.
            .unwrap_or_else(|error| error.as_bytes().iter().map(|&b| char::from(b)).collect());
        let document = Document::parse(&text).map_err(|source| Error::Xml {
            path: file.clone(),
            source,
        })?;
        let root = document.root_element();
        let is_scoring = file.file_name().is_some_and(|name| name == "bareme.xml");
        match module {
            Module::Layout if is_scoring => question_names(&db, root),
            Module::Layout => layout(&db, root, time(file)?),
            Module::Capture => capture(&db, root, file, time(file)?),
            Module::Scoring if is_scoring => scoring(&db, root),
            Module::Scoring => marks(&db, root),
            Module::Association => association(&db, root),
            Module::Report => Ok(()),
        }
        .map_err(Error::sql(module))?;
    }
    db.commit().map_err(Error::sql(module))
}

/// Seconds since 1970 of the last change.
fn time(path: &Path) -> Result<i64> {
    let modified = fs::metadata(path).and_then(|file| file.modified());
    let time = modified
        .map_err(Error::io(path))?
        .duration_since(UNIX_EPOCH);
    Ok(time.map_or(0, |time| time.as_secs().cast_signed()))
}

/// Elements with this name.
fn all<'a, 'i>(node: Node<'a, 'i>, name: &str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(move |n| n.has_tag_name(name))
}

fn first<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    all(node, name).next()
}

/// Elements with this name by identifier: the last one wins, as in AMC.
fn by_id<'a, 'i>(node: Node<'a, 'i>, name: &str) -> BTreeMap<&'a str, Node<'a, 'i>> {
    all(node, name)
        .filter_map(|n| Some((n.attribute("id")?, n)))
        .collect()
}

/// The same, with numbers only.
fn by_number<'a, 'i>(node: Node<'a, 'i>, name: &str) -> BTreeMap<i64, Node<'a, 'i>> {
    let nodes = by_id(node, name).into_iter();
    nodes
        .filter(|(id, _)| id.bytes().all(|byte| byte.is_ascii_digit()))
        .filter_map(|(id, node)| Some((id.parse().ok()?, node)))
        .collect()
}

/// Value in an attribute or in an element.
fn value<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attribute(name).or_else(|| first(node, name)?.text())
}

/// What is true for Perl.
fn flag(node: Node, name: &str) -> bool {
    value(node, name).is_some_and(|value| !matches!(value, "" | "0"))
}

/// Sheet, page and checksum in `+1/2/53+`.
fn page_id(id: &str) -> Option<[i64; 3]> {
    let id = id.strip_prefix('+').unwrap_or(id);
    let mut numbers = id.strip_suffix('+').unwrap_or(id).split('/');
    let mut next = || {
        let number = numbers.next()?;
        let digits = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| number.parse().ok())?
    };
    let page = [next()?, next()?, next()?];
    numbers.next().is_none().then_some(page)
}

type Done = rusqlite::Result<()>;

/// Runs a command with the given values, then others from the XML.
fn insert(db: &Connection, sql: &str, given: &[&dyn ToSql], node: Node, names: &[&str]) -> Done {
    let values: Vec<_> = names.iter().map(|name| value(node, name)).collect();
    let values = values.iter().map(|value| value as &dyn ToSql);
    let values: Vec<_> = given.iter().copied().chain(values).collect();
    db.prepare_cached(sql)?.execute(&*values).map(drop)
}

fn layout(db: &Connection, root: Node, time: i64) -> Done {
    if !root.has_tag_name("mep") {
        return Ok(());
    }
    let Some([student, page, checksum]) = root.attribute("id").and_then(page_id) else {
        return Ok(());
    };
    let source = value(root, "src");
    let find = "SELECT sourceid FROM layout_source WHERE src IS ? AND timestamp=?";
    let mut find = db.prepare_cached(find)?;
    let known = find.query_row(params![source, time], |row| row.get(0));
    let source: i64 = if let Some(id) = known.optional()? {
        id
    } else {
        db.execute(
            "INSERT INTO layout_source (src,timestamp) VALUES (?,?)",
            params![source, time],
        )?;
        db.last_insert_rowid()
    };
    insert(
        db,
        "INSERT OR REPLACE INTO layout_page (student,page,checksum,sourceid,subjectpage,dpi,width,height,markdiameter)
         VALUES (?,?,?,?,?,?,?,?,?)",
        &[&student, &page, &checksum, &source],
        root,
        &["page", "dpi", "tx", "ty", "diametremarque"],
    )?;
    for name in all(root, "nom") {
        insert(
            db,
            // ZONE_FLAGS_ID
            "INSERT INTO layout_zone (student,page,zone,flags,xmin,xmax,ymin,ymax) VALUES (?,?,'__n',1,?,?,?,?)",
            &[&student, &page],
            name,
            &["xmin", "xmax", "ymin", "ymax"],
        )?;
    }
    for answer in all(root, "case") {
        insert(
            db,
            "INSERT OR REPLACE INTO layout_box (student,page,role,question,answer,xmin,xmax,ymin,ymax,flags)
             VALUES (?,?,1,?,?,?,?,?,?,0)",
            &[&student, &page],
            answer,
            &["question", "reponse", "xmin", "xmax", "ymin", "ymax"],
        )?;
    }
    for digit in all(root, "chiffre") {
        insert(
            db,
            "INSERT OR REPLACE INTO layout_digit (student,page,numberid,digitid,xmin,xmax,ymin,ymax)
             VALUES (?,?,?,?,?,?,?,?)",
            &[&student, &page],
            digit,
            &["n", "i", "xmin", "xmax", "ymin", "ymax"],
        )?;
    }
    for (corner, mark) in by_id(root, "coin") {
        insert(
            db,
            "INSERT OR REPLACE INTO layout_mark (student,page,corner,x,y) VALUES (?,?,?,?,?)",
            &[&student, &page, &corner],
            mark,
            &["x", "y"],
        )?;
    }
    Ok(())
}

fn question_names(db: &Connection, root: Node) -> Done {
    for student in by_number(root, "etudiant").into_values() {
        for (question, node) in by_number(student, "question") {
            let Some(title) = value(node, "titre") else {
                continue;
            };
            db.prepare_cached(
                "INSERT OR IGNORE INTO layout_question (question,name) VALUES (?,?)",
            )?
            .execute(params![question, title])?;
        }
    }
    Ok(())
}

fn capture(db: &Connection, root: Node, file: &Path, time: i64) -> Done {
    if !root.has_tag_name("analyse") {
        return Ok(());
    }
    let Some((id, [student, page, _])) =
        root.attribute("id").and_then(|id| Some((id, page_id(id)?)))
    else {
        return Ok(());
    };
    // There can be a file for the scan and another one for what was changed by
    // hand.
    db.prepare_cached("INSERT OR IGNORE INTO capture_page (student,page,copy) VALUES (?,?,0)")?
        .execute([student, page])?;
    let zone = |kind: i64, a: &str, b: &str| -> rusqlite::Result<i64> {
        let zone = params![student, page, kind, a, b];
        db.prepare_cached(
            "INSERT OR IGNORE INTO capture_zone (student,page,copy,type,id_a,id_b) VALUES (?,?,0,?,?,?)",
        )?
        .execute(zone)?;
        db.prepare_cached(
            "SELECT zoneid FROM capture_zone WHERE student=? AND page=? AND copy=0 AND type=? AND id_a=? AND id_b=?",
        )?
        .query_row(zone, |row| row.get(0))
    };
    let boxes = all(root, "case")
        .filter_map(|node| Some((node, value(node, "question")?, value(node, "reponse")?)));

    if flag(root, "manuel") {
        db.execute(
            "UPDATE capture_page SET timestamp_manual=?3 WHERE student=?1 AND page=?2",
            [student, page, time],
        )?;
        for (node, question, answer) in boxes {
            let zone = zone(ZONE_BOX, question, answer)?;
            db.prepare_cached("UPDATE capture_zone SET manual=? WHERE zoneid=?")?
                .execute(params![value(node, "r"), zone])?;
        }
        return created(db, student, page);
    }

    let transformation = first(root, "transformation");
    let parameters = transformation.and_then(|node| first(node, "parametres"));
    let parameter = |name| parameters.and_then(|node| value(node, name));
    // Images have the numbers of the page in their names.
    let name = id.trim_matches(['+', '/']).replace('/', "-");
    let folder = file.parent().unwrap_or(Path::new(""));
    let scan = format!("page-{name}.jpg");
    let annotated = folder.join("corrections").join("jpg").join(&scan);
    let annotation = fs::metadata(&annotated).is_ok_and(|file| file.is_file());
    let annotation = annotation.then(|| self::time(&annotated).unwrap_or(0));
    db.execute(
        "UPDATE capture_page SET timestamp_auto=?3,src=?4,mse=?5,a=?6,b=?7,c=?8,d=?9,e=?10,f=?11,
           layout_image=?12,annotated=?13,timestamp_annotate=?14
         WHERE student=?1 AND page=?2",
        params![
            student,
            page,
            time,
            value(root, "src"),
            transformation.and_then(|node| value(node, "mse")),
            parameter("a"),
            parameter("b"),
            parameter("c"),
            parameter("d"),
            parameter("e"),
            parameter("f"),
            folder.join(&scan).is_file().then_some(&scan),
            annotation.map(|_| &scan),
            annotation,
        ],
    )?;
    if let Some(frame) = first(root, "cadre") {
        corners(db, frame, zone(ZONE_FRAME, "0", "0")?, POSITION_BOX)?;
    }
    if let Some(name_field) = first(root, "nom") {
        let zone = zone(ZONE_NAME, "0", "0")?;
        corners(db, name_field, zone, POSITION_BOX)?;
        let image = format!("nom-{name}.jpg");
        if folder.join(&image).is_file() {
            db.execute(
                "UPDATE capture_zone SET image=? WHERE zoneid=?",
                params![image, zone],
            )?;
        }
    }
    let measured = by_id(root, "casetest");
    for (node, question, answer) in boxes {
        let zone = zone(ZONE_BOX, question, answer)?;
        // The database has the content of these images since its version 2.
        let image = format!("zooms/{student}-{page}/{question}-{answer}.png");
        let image = fs::read(folder.join(image)).ok();
        db.prepare_cached(
            "UPDATE capture_zone SET total=?,black=?,image='',imagedata=? WHERE zoneid=?",
        )?
        .execute(params![
            value(node, "pixels"),
            value(node, "pixelsnoirs"),
            image,
            zone
        ])?;
        corners(db, node, zone, POSITION_BOX)?;
        if let Some(node) = node.attribute("id").and_then(|id| measured.get(id)) {
            corners(db, *node, zone, POSITION_MEASURE)?;
        }
    }
    created(db, student, page)
}

/// Date of the first capture, as in the upgrade to version 6.
fn created(db: &Connection, student: i64, page: i64) -> Done {
    db.execute(
        "UPDATE capture_page SET created_at=CASE
           WHEN timestamp_auto>0 AND (timestamp_manual<=0 OR timestamp_auto<timestamp_manual)
           THEN timestamp_auto ELSE timestamp_manual END
         WHERE student=? AND page=?",
        [student, page],
    )
    .map(drop)
}

fn corners(db: &Connection, node: Node, zone: i64, kind: i64) -> Done {
    for (corner, node) in by_id(node, "coin") {
        insert(
            db,
            "INSERT OR REPLACE INTO capture_position (zoneid,type,corner,x,y) VALUES (?,?,?,?,?)",
            &[&zone, &kind, &corner],
            node,
            &["x", "y"],
        )?;
    }
    Ok(())
}

fn scoring(db: &Connection, root: Node) -> Done {
    let main = |student: i64, node| -> Done {
        if let Some(strategy) = value(node, "main") {
            db.prepare_cached("INSERT INTO scoring_main (student,strategy) VALUES (?,?)")?
                .execute(params![student, strategy])?;
        }
        Ok(())
    };
    main(-1, root)?;
    if let Some(default) = by_id(root, "etudiant").get("defaut") {
        let questions = by_id(*default, "question");
        for (id, kind) in [("S", QUESTION_SIMPLE), ("M", QUESTION_MULTIPLE)] {
            if let Some(strategy) = questions.get(id).and_then(|node| value(*node, "bareme")) {
                db.execute(
                    "UPDATE scoring_default SET strategy=? WHERE type=?",
                    params![strategy, kind],
                )?;
            }
        }
    }
    let mut titles = BTreeMap::new();
    for (student, node) in by_number(root, "etudiant") {
        main(student, node)?;
        for (question, node) in by_number(node, "question") {
            if let Some(title) = value(node, "titre") {
                titles.entry(question).or_insert(title);
            }
            let kind = match flag(node, "multiple") {
                true => QUESTION_MULTIPLE,
                false => QUESTION_SIMPLE,
            };
            insert(
                db,
                "INSERT INTO scoring_question (student,question,type,indicative,strategy) VALUES (?,?,?,?,?)",
                &[&student, &question, &kind, &flag(node, "indicative")],
                node,
                &["bareme"],
            )?;
            for (answer, node) in by_id(node, "reponse") {
                insert(
                    db,
                    "INSERT INTO scoring_answer (student,question,answer,correct,strategy) VALUES (?,?,?,?,?)",
                    &[&student, &question, &answer],
                    node,
                    &["bonne", "bareme"],
                )?;
            }
        }
    }
    for (question, title) in titles {
        db.execute(
            "INSERT INTO scoring_title (question,title) VALUES (?,?)",
            params![question, title],
        )?;
    }
    Ok(())
}

fn marks(db: &Connection, root: Node) -> Done {
    let variables = [
        ("darkness_threshold", "seuil"),
        ("mark_floor", "notemin"),
        ("mark_max", "notemax"),
        ("ceiling", "plafond"),
        ("rounding", "arrondi"),
        ("granularity", "grain"),
    ];
    let variables = variables.map(|(name, option)| (name, value(root, option)));
    for (name, value) in variables
        .into_iter()
        .chain([("darkness_threshold_up", Some("1"))])
    {
        if value.is_some() {
            db.execute(
                "INSERT OR REPLACE INTO scoring_variables (name,value) VALUES (?,?)",
                params![name, value],
            )?;
        }
    }
    // The other ones are the average and the maximum.
    for (student, node) in by_number(root, "copie") {
        let total = first(node, "total").unwrap_or(node);
        insert(
            db,
            "INSERT INTO scoring_mark (student,copy,total,max,mark) VALUES (?,0,?,?,?)",
            &[&student],
            total,
            &["total", "max", "note"],
        )?;
        for (title, node) in by_id(node, "question") {
            insert(
                db,
                "INSERT INTO scoring_score (student,copy,question,score,max,why)
                 VALUES (?,0,(SELECT question FROM scoring_title WHERE title=?),?,?,?)",
                &[&student, &title],
                node,
                &["note", "max", "raison"],
            )?;
        }
        for (code, node) in by_id(node, "code") {
            db.execute(
                "INSERT INTO scoring_code (student,copy,code,value,direct) VALUES (?,0,?,?,?)",
                params![student, code, node.text(), DIRECT_MARK],
            )?;
        }
    }
    Ok(())
}

fn association(db: &Connection, root: Node) -> Done {
    for (name, option) in [("key_in_list", "liste_key"), ("code", "notes_id")] {
        if let Some(value) = value(root, option) {
            db.execute(
                "INSERT OR REPLACE INTO association_variables (name,value) VALUES (?,?)",
                [name, value],
            )?;
        }
    }
    for (student, node) in by_id(root, "copie") {
        insert(
            db,
            "INSERT INTO association_association (student,copy,manual,auto) VALUES (?,0,?,?)",
            &[&student],
            node,
            &["manuel", "auto"],
        )?;
    }
    Ok(())
}
