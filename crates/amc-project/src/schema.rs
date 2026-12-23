//! Tables of the databases, as AMC creates them.

use crate::Module;

/// Commands that create the tables of a database, except its variables.
pub(crate) fn tables(module: Module) -> &'static str {
    match module {
        Module::Layout => LAYOUT,
        Module::Capture => CAPTURE,
        Module::Scoring => SCORING,
        Module::Association => ASSOCIATION,
        Module::Report => REPORT,
    }
}

const LAYOUT: &str = "
CREATE TABLE IF NOT EXISTS layout_page (student INTEGER, page INTEGER, checksum INTEGER, sourceid INTEGER, subjectpage INTEGER, dpi REAL, width REAL, height REAL, markdiameter REAL, PRIMARY KEY (student,page));
CREATE TABLE IF NOT EXISTS layout_mark (student INTEGER, page INTEGER, corner INTEGER, x REAL, y REAL, PRIMARY KEY (student,page,corner));
CREATE TABLE IF NOT EXISTS layout_zone (student INTEGER, page INTEGER, zone TEXT, flags INTEGER DEFAULT 0, xmin REAL, xmax REAL, ymin REAL, ymax REAL );
CREATE INDEX IF NOT EXISTS layout_index_zone ON layout_zone (student,page);
CREATE TABLE IF NOT EXISTS layout_box (student INTEGER, page INTEGER, role INTEGER DEFAULT 1, question INTEGER, answer INTEGER, xmin REAL, xmax REAL, ymin REAL, ymax REAL, flags INTEGER DEFAULT 0, char TEXT, PRIMARY KEY (student,role,question,answer));
CREATE INDEX IF NOT EXISTS layout_index_box_studentpage ON layout_box (student,page,role);
CREATE TABLE IF NOT EXISTS layout_digit (student INTEGER, page INTEGER, numberid INTEGER, digitid INTEGER, xmin REAL, xmax REAL, ymin REAL, ymax REAL, PRIMARY KEY(student,page,numberid,digitid));
CREATE TABLE IF NOT EXISTS layout_source (sourceid INTEGER PRIMARY KEY, src TEXT, timestamp INTEGER);
CREATE TABLE IF NOT EXISTS layout_question (question INTEGER PRIMARY KEY, name TEXT);
CREATE TABLE IF NOT EXISTS layout_association (student INTEGER PRIMARY KEY, id TEXT, filename TEXT);
CREATE TABLE IF NOT EXISTS layout_char (question INTEGER, answer INTEGER, char TEXT);
CREATE UNIQUE INDEX IF NOT EXISTS layout_index_char ON layout_char (question,answer);
CREATE TABLE IF NOT EXISTS layout_questionnum (student INTEGER, question INTEGER, number TEXT, PRIMARY KEY(student,question));
CREATE TABLE IF NOT EXISTS layout_correctedpages (student INTEGER, page INTEGER);
CREATE INDEX IF NOT EXISTS layout_index_cp_student ON layout_correctedpages (student);
CREATE INDEX IF NOT EXISTS layout_index_cp_page ON layout_correctedpages (page);
CREATE TABLE IF NOT EXISTS layout_defects (kind TEXT, h1 TEXT, h2 TEXT, class INTEGER, ok INTEGER);
";

const CAPTURE: &str = "
CREATE TABLE IF NOT EXISTS capture_page (src TEXT, student INTEGER, page INTEGER, copy INTEGER DEFAULT 0, timestamp_auto INTEGER DEFAULT 0, timestamp_manual INTEGER DEFAULT 0, a REAL, b REAL, c REAL, d REAL, e REAL, f REAL, mse REAL, layout_image TEXT, annotated TEXT, timestamp_annotate INTEGER, overwritten INTEGER DEFAULT 0, created_at INTEGER NOT NULL DEFAULT (unixepoch(current_timestamp)), PRIMARY KEY (student,page,copy));
CREATE TABLE IF NOT EXISTS capture_zone (zoneid INTEGER PRIMARY KEY, student INTEGER, page INTEGER, copy INTEGER, type INTEGER, id_a INTEGER, id_b INTEGER, total INTEGER DEFAULT -1, black INTEGER DEFAULT -1, manual REAL DEFAULT -1, image TEXT, imagedata BLOB);
CREATE TABLE IF NOT EXISTS capture_position (zoneid INTEGER, corner INTEGER, x REAL, y REAL, type INTEGER, PRIMARY KEY (zoneid,corner,type));
CREATE TABLE IF NOT EXISTS capture_failed (filename TEXT UNIQUE, timestamp INTEGER);
CREATE UNIQUE INDEX IF NOT EXISTS capture_index_zone ON capture_zone (student,page,copy,type,id_a,id_b);
CREATE INDEX IF NOT EXISTS capture_index_zone_nopage ON capture_zone (student,copy,type,id_a,id_b);
";

const SCORING: &str = "
CREATE TABLE IF NOT EXISTS scoring_title (question INTEGER, title TEXT);
CREATE TABLE IF NOT EXISTS scoring_default (type INTEGER, strategy TEXT);
CREATE TABLE IF NOT EXISTS scoring_main (student INTEGER, strategy TEXT);
CREATE TABLE IF NOT EXISTS scoring_question (student INTEGER, question INTEGER, type INTEGER, indicative INTEGER DEFAULT 0, strategy TEXT, PRIMARY KEY (student,question));
CREATE TABLE IF NOT EXISTS scoring_answer (student INTEGER, question INTEGER, answer INTEGER, correct INTEGER, strategy INTEGER, PRIMARY KEY (student,question,answer));
CREATE TABLE IF NOT EXISTS scoring_alias (student INTEGER,see INTEGER);
CREATE TABLE IF NOT EXISTS scoring_score (student INTEGER, copy INTEGER, question INTEGER, score REAL, why TEXT, max REAL, PRIMARY KEY (student,copy,question));
CREATE TABLE IF NOT EXISTS scoring_mark (student INTEGER, copy INTEGER, total REAL, max REAL, mark REAL, PRIMARY KEY (student,copy));
CREATE TABLE IF NOT EXISTS scoring_code (student INTEGER, copy INTEGER, code TEXT, value TEXT, direct INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (student,copy,code));
CREATE TABLE IF NOT EXISTS scoring_external (student INTEGER, copy INTEGER, question INTEGER, score REAL, PRIMARY KEY (student,copy,question));
INSERT INTO scoring_default (type,strategy) SELECT 1,'' WHERE NOT EXISTS (SELECT * FROM scoring_default);
INSERT INTO scoring_default (type,strategy) SELECT 2,'' WHERE NOT EXISTS (SELECT * FROM scoring_default WHERE type=2);
";

const ASSOCIATION: &str = "
CREATE TABLE IF NOT EXISTS association_association (student INTEGER, copy INTEGER, manual TEXT, auto TEXT, PRIMARY KEY (student,copy));
CREATE TABLE IF NOT EXISTS association_anonymize (student INTEGER, copy INTEGER, anonymousid TEXT, PRIMARY KEY (student,copy));
CREATE INDEX IF NOT EXISTS association_index_anonymous ON association_anonymize (anonymousid);
INSERT OR IGNORE INTO association_variables (name,value) VALUES ('code_storage','full');
";

const REPORT: &str = "
CREATE TABLE IF NOT EXISTS report_student (type INTEGER, file TEXT, student INTEGER, copy INTEGER DEFAULT 0, timestamp INTEGER, mail_status INTEGER DEFAULT 0, mail_timestamp INTEGER DEFAULT 0, mail_message TEXT, PRIMARY KEY (type,student,copy));
CREATE TABLE IF NOT EXISTS report_directory (type INTEGER PRIMARY KEY, directory TEXT);
INSERT OR IGNORE INTO report_directory (type,directory) VALUES (1,'cr/corrections/pdf'), (2,'cr/corrections/pdf'), (4,'anonymous');
";
