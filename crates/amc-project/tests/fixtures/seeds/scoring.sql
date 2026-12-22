CREATE TABLE scoring_variables (name TEXT UNIQUE, value TEXT);
INSERT INTO scoring_variables VALUES ('version','1'),('mark_max','20');
CREATE TABLE scoring_mark (student INTEGER, copy INTEGER, total REAL, max REAL, mark REAL, PRIMARY KEY (student,copy));
INSERT INTO scoring_mark VALUES (1,0,7.5,10,15);
CREATE TABLE scoring_code (student INTEGER, copy INTEGER, code TEXT, value TEXT, PRIMARY KEY (student,copy,code));
INSERT INTO scoring_code VALUES (1,0,'student','0042');
