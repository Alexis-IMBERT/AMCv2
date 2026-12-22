-- Tables d'AMC utiles à la notation.
-- layout
CREATE TABLE layout_variables (name TEXT UNIQUE, value TEXT);
CREATE TABLE layout_box (student INTEGER, page INTEGER, role INTEGER DEFAULT 1, question INTEGER, answer INTEGER, xmin REAL, xmax REAL, ymin REAL, ymax REAL, flags INTEGER DEFAULT 0, char TEXT, PRIMARY KEY (student,role,question,answer));
-- capture
CREATE TABLE capture_variables (name TEXT UNIQUE, value TEXT);
CREATE TABLE capture_page(src TEXT,student INTEGER,page INTEGER,copy INTEGER DEFAULT 0,timestamp_auto INTEGER DEFAULT 0,timestamp_manual INTEGER DEFAULT 0,a REAL,b REAL,c REAL,d REAL,e REAL,f REAL,mse REAL,layout_image TEXT,annotated TEXT,timestamp_annotate INTEGER,overwritten INTEGER DEFAULT 0,created_at INTEGER NOT NULL DEFAULT (unixepoch(current_timestamp)),PRIMARY KEY (student,page,copy));
CREATE TABLE capture_zone(zoneid INTEGER PRIMARY KEY,student INTEGER,page INTEGER,copy INTEGER,type INTEGER,id_a INTEGER,id_b INTEGER,total INTEGER DEFAULT -1,black INTEGER DEFAULT -1,manual REAL DEFAULT -1,image TEXT,imagedata BLOB);
-- scoring
CREATE TABLE scoring_variables (name TEXT UNIQUE, value TEXT);
CREATE TABLE scoring_title (question INTEGER, title TEXT);
CREATE TABLE scoring_default (type INTEGER, strategy TEXT);
CREATE TABLE scoring_main (student INTEGER, strategy TEXT);
CREATE TABLE scoring_question (student INTEGER, question INTEGER, type INTEGER, indicative INTEGER DEFAULT 0, strategy TEXT, PRIMARY KEY (student,question));
CREATE TABLE scoring_answer (student INTEGER, question INTEGER, answer INTEGER, correct INTEGER, strategy INTEGER, PRIMARY KEY (student,question,answer));
CREATE TABLE scoring_alias (student INTEGER,see INTEGER);
CREATE TABLE scoring_score (student INTEGER, copy INTEGER, question INTEGER, score REAL, why TEXT, max REAL, PRIMARY KEY (student,copy,question));
CREATE TABLE scoring_mark (student INTEGER, copy INTEGER, total REAL, max REAL, mark REAL, PRIMARY KEY (student,copy));
CREATE TABLE scoring_code (student INTEGER, copy INTEGER, code TEXT, value TEXT, direct INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (student,copy,code));
CREATE TABLE scoring_external (student INTEGER, copy INTEGER, question INTEGER, score REAL, PRIMARY KEY (student,copy,question));
