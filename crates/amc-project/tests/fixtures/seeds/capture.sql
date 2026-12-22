CREATE TABLE capture_variables (name TEXT UNIQUE, value TEXT);
INSERT INTO capture_variables VALUES ('version','1');
CREATE TABLE capture_page (src TEXT, student INTEGER, page INTEGER, copy INTEGER DEFAULT 0, timestamp_auto INTEGER DEFAULT 0, timestamp_manual INTEGER DEFAULT 0, a REAL, b REAL, c REAL, d REAL, e REAL, f REAL, mse REAL, layout_image TEXT, annotated TEXT, timestamp_annotate INTEGER, PRIMARY KEY (student,page,copy));
INSERT INTO capture_page VALUES
 ('%PROJET/scans/1.png',1,1,0,1300000000,-1,1.5,0,0,1.5,3,4,0.25,'page-1-1.jpg',NULL,NULL),
 (NULL,2,1,0,-1,1300000500,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL),
 ('%PROJET/scans/3.png',3,1,0,1300000100,1300000900,1,0,0,1,0,0,0.5,NULL,'3.jpg',1300001000);
CREATE TABLE capture_zone (zoneid INTEGER PRIMARY KEY, student INTEGER, page INTEGER, copy INTEGER, type INTEGER, id_a INTEGER, id_b INTEGER, total INTEGER DEFAULT -1, black INTEGER DEFAULT -1, manual REAL DEFAULT -1, image TEXT);
INSERT INTO capture_zone VALUES
 (1,1,1,0,4,1,1,900,450,-1,'1-1/1-1.png'),
 (2,1,1,0,4,1,2,900,12,-1,'absent.png'),
 (3,1,1,0,2,0,0,-1,-1,-1,'name-1.jpg'),
 (4,2,1,0,4,1,1,-1,-1,1,NULL);
CREATE TABLE capture_position (zoneid INTEGER, corner INTEGER, x REAL, y REAL, type INTEGER, PRIMARY KEY (zoneid,corner,type));
INSERT INTO capture_position VALUES (1,1,10.5,20.5,1),(1,2,30.5,20.5,1);
CREATE TABLE capture_failed (filename TEXT UNIQUE, timestamp INTEGER);
INSERT INTO capture_failed VALUES ('%PROJET/scans/raté.png',1300000000);
