-- Four sheets. The code of the third is not in the list, and the last two
-- have the same code. Boxes are ticked from a darkness of 0.5.
INSERT INTO layout_variables (name,value) VALUES ('build:codedigit','squarebrackets');
INSERT INTO scoring_variables (name,value) VALUES
  ('darkness_threshold','0.5'), ('darkness_threshold_up','1'), ('fake','0');
INSERT INTO scoring_title (question,title) VALUES
  (1,'10'), (2,'9'), (3,'number[1]'), (4,'é "quoted"');
INSERT INTO capture_page (student,page,copy,timestamp_auto,timestamp_annotate,created_at) VALUES
  (1,1,0,1,1,1700000300), (2,1,0,1,1,1700000100), (3,1,0,1,1,1700000200),
  (4,1,1,1,1,1700000500), (4,1,2,1,1,1700000400);
INSERT INTO scoring_mark (student,copy,total,max,mark) VALUES
  (1,0,3,4,15.5), (2,0,1.25,4,6.25), (3,0,4,4,20), (4,1,0,4,0), (4,2,2,4,10);
INSERT INTO scoring_code (student,copy,code,value) VALUES
  (1,0,'number','17'), (2,0,'number','0250'), (3,0,'number','9999'),
  (4,1,'number','1403'), (4,2,'number','1403');
INSERT INTO scoring_score (student,copy,question,score,max) VALUES
  (1,0,1,1,1), (1,0,2,0.3333333333333333,1), (1,0,4,-0.5,1), (2,0,1,0,1), (3,0,1,1,1);
INSERT INTO capture_zone (student,page,copy,type,id_a,id_b,total,black,manual) VALUES
  (1,1,0,4,1,1,100,90,-1), (1,1,0,4,1,2,100,49,-1), (1,1,0,4,1,3,100,50,-1),
  (1,1,0,4,2,0,100,80,-1), (1,1,0,4,2,1,100,80,0), (1,1,0,4,2,2,100,0,1),
  (2,1,0,4,1,1,0,0,-1), (2,1,0,4,1,2,100,60,-1),
  (3,1,0,4,2,0,100,10,-1), (3,1,0,4,2,1,100,10,-1);
