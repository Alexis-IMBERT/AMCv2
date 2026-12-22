CREATE TABLE report_variables (name TEXT UNIQUE, value TEXT);
INSERT INTO report_variables VALUES ('version','1');
CREATE TABLE report_student (type INTEGER, file TEXT, student INTEGER, copy INTEGER DEFAULT 0, timestamp INTEGER, PRIMARY KEY (type,student,copy));
INSERT INTO report_student VALUES (1,'0042.pdf',1,0,1300000000);
CREATE TABLE report_directory (type INTEGER PRIMARY KEY, directory TEXT);
INSERT INTO report_directory VALUES (1,'cr/corrections/pdf'),(2,'cr/corrections/pdf');
