#!/bin/sh
# Associe les copies d'un projet et exporte ses notes avec AMC, qui doit être
# installé. Les résultats servent aux tests de `amc-report`.
#
# Usage : students.sh [DOSSIER_DES_SCRIPTS_AMC]
set -eu

scripts=${1:-/usr/lib/AMC/perl}
fixtures=$(cd "$(dirname "$0")/../../crates/amc-report/tests/fixtures/exam" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# L'ordre des noms dépend de la langue, et les titres sont ceux d'AMC en anglais.
export LC_ALL=fr_FR.UTF-8 LANGUAGE=en

mkdir "$work/data"
cp "$fixtures/options.xml" "$fixtures/students.csv" "$work"
perl -MAMC::Data -MAMC::Basic -e '
  my $data = AMC::Data->new(shift);
  $data->module($_) for qw(layout capture scoring association report);
' "$work/data"
for module in layout capture scoring; do
  # Une instruction peut occuper plusieurs lignes : `;` la termine.
  sed '/^--/d' "$fixtures/project.sql" |
    perl -0777 -ne "print grep { /INTO ${module}_/ } split /(?<=;\n)/" |
    sqlite3 "$work/data/$module.sqlite"
done

list="--data $work/data"
perl "$scripts/AMC-association-auto.pl" $list --liste "$work/students.csv" \
  --liste-key id --notes-id number 2>/dev/null
sqlite3 -csv -nullvalue NULL "$work/data/association.sqlite" \
  'SELECT student,copy,auto,manual FROM association_association ORDER BY student,copy' \
  >"$fixtures/association.csv"

# Une ligne par export : nom, ordre, étudiants absents, cases cochées, décimale.
while read -r name order absent ticked decimal; do
  perl "$scripts/AMC-export.pl" --module CSV $list --fich-noms "$work/students.csv" \
    --association-key id --sort "$order" --useall "$absent" \
    --option-out separateur=';' --option-out "ticked=${ticked#-}" \
    --option-out "decimal=$decimal" \
    --option-out columns=student.copy,student.key,student.name,group \
    --output "$fixtures/$name.csv"
done <<LIST
name n 1 - ,
digits r 0 01 .
letters i 0 AB ,
lowest m 1 - ,
line l 1 - ,
LIST

# Le tableur a besoin de quelques données de plus.
sed '/^--/d' "$fixtures/spreadsheet.sql" | sqlite3 "$work/data/scoring.sqlite"
while read -r name groups statistics; do
  perl "$scripts/AMC-export.pl" --module ods $list --fich-noms "$work/students.csv" \
    --association-key id --sort i --useall 0 --option-out nom=Exam \
    --option-out "groupsums=$groups" --option-out groupsep=: \
    --option-out "stats=${statistics#-}" --option-out "statsindic=${statistics#-}" \
    --option-out columns=student.copy,student.key,student.name \
    --output "$work/$name.ods" 2>/dev/null
  python3 -I "$(dirname "$0")/cells.py" "$work/$name.ods" >"$fixtures/$name.cells"
done <<LIST
sums 1 -
percentages 2 -
statistics 0 v
LIST

# Thèmes, décrits dans deux fichiers.
cp "$fixtures/topics.yml" "$fixtures/topics-common.yml" "$work"
perl "$scripts/AMC-export.pl" --module CSV --project-dir "$work" $list \
  --fich-noms "$work/students.csv" --association-key id --sort i --useall 0 \
  --option-out separateur=';' --option-out decimal=. --option-out columns=student.copy \
  --output "$fixtures/topics.csv"
