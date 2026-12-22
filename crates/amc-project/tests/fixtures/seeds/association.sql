CREATE TABLE association_variables (name TEXT UNIQUE, value TEXT);
INSERT INTO association_variables VALUES ('version','1'),('code_storage','full');
CREATE TABLE association_association (student INTEGER, copy INTEGER, manual TEXT, auto TEXT, PRIMARY KEY (student,copy));
INSERT INTO association_association VALUES (1,0,NULL,'0042'),(2,0,'','0043');
