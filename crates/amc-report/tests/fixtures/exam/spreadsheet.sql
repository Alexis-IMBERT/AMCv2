-- Added to project.sql for the spreadsheets: two groups of questions, scores
-- for each reason, and an indicative question.
INSERT INTO scoring_variables (name,value) VALUES
  ('mark_max','20'), ('mark_null','1'), ('mark_floor','0'), ('ceiling','1'),
  ('rounding','n'), ('granularity','0.5');
INSERT INTO scoring_title (question,title) VALUES
  (5,'g:a'), (6,'g:b'), (7,'h:a'), (8,'opinion');
INSERT INTO scoring_question (student,question,type,indicative) VALUES
  (1,1,1,0), (1,2,1,0), (1,3,1,0), (1,4,1,0), (1,5,1,0), (1,6,1,0), (1,7,1,0), (1,8,1,1),
  (2,1,1,0), (2,5,1,0), (2,6,1,0), (2,8,1,1), (3,1,1,0), (3,5,1,0), (3,6,1,0), (3,7,1,0),
  (3,8,1,1), (4,5,1,0), (4,6,1,0), (4,7,1,0), (4,8,1,1);
INSERT INTO scoring_score (student,copy,question,score,max,why) VALUES
  (1,0,5,1,1,''), (1,0,6,0.25,2,''), (1,0,7,0,1,'V'), (1,0,8,1,1,''),
  (2,0,5,-1,1,'E'), (2,0,6,2,2,''), (2,0,8,0,1,'V'),
  (3,0,5,0,1,'C'), (3,0,6,1.5,2,''), (3,0,7,1,1,''), (3,0,8,0,1,''),
  (4,1,5,1,1,''), (4,1,6,0,2,'V'), (4,1,7,0.5,1,''), (4,1,8,1,1,''),
  (4,2,5,0,1,''), (4,2,6,1,2,''), (4,2,7,1,1,''), (4,2,8,0,1,'E');
INSERT INTO scoring_answer (student,question,answer,correct) VALUES
  (1,1,1,1), (1,1,2,0), (1,1,3,0), (2,1,1,0), (2,1,2,0), (1,2,0,1), (1,2,1,0), (1,2,2,0);
UPDATE scoring_score SET why='' WHERE why IS NULL;
UPDATE scoring_mark SET total=(SELECT SUM(score) FROM scoring_score AS s
  WHERE s.student=scoring_mark.student AND s.copy=scoring_mark.copy AND question<>8);
UPDATE scoring_mark SET mark=CASE student WHEN 1 THEN 11 WHEN 2 THEN 6 WHEN 3 THEN 17.5
  WHEN 4 THEN CASE copy WHEN 1 THEN 8 ELSE 10.5 END END;
