#!/usr/bin/env python3
"""Compares subjects in LaTeX or AMC-TXT with their translation to Typst.

    typst.py [--amcv2 PATH] [--marks] [--sheets N] [--keep FOLDER] SOURCE...

Each source is compiled as it is, then translated and compiled with Typst. The two
subjects must have the same boxes on the same pages. With --marks, the same boxes are
ticked on simulated scans of both, which must get the same marks. The words that are
not in both are shown: formulas and drawings are not read the same way, so this is for
a person to look at.

It needs pdftoppm, pdftotext, Pillow and numpy.
"""

import argparse
import hashlib
import json
import random
import re
import shutil
import sqlite3
import statistics
import subprocess
import tempfile
import unicodedata
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

OPTIONS = """<?xml version="1.0" encoding="UTF-8"?>
<projetAMC>
  <texsrc>%PROJET/{source}</texsrc>
  <filter>{filter}</filter>
  <moteur_latex_b>{engine}</moteur_latex_b>
  <nombre_copies>{sheets}</nombre_copies>
  <seuil>0.5</seuil>
  <seuil_up>1</seuil_up>
  <prepare_solution>1</prepare_solution>
  <prepare_catalog>1</prepare_catalog>
  <prepare_indiv_solution>1</prepare_indiv_solution>
</projetAMC>
"""
DPI = 150


class Failure(Exception):
    pass


def engine(text):
    if re.search(r"fontspec|xltxtra|polyglossia|xelatex", text):
        return "xelatex"
    return "lualatex" if "directlua" in text else "pdflatex"


class Project:
    def __init__(self, amcv2, folder, source, options):
        self.amcv2, self.folder = amcv2, folder
        (folder / "data").mkdir(exist_ok=True)
        (folder / "options.xml").write_text(OPTIONS.format(source=source, **options))

    def run(self, command, *arguments):
        words = [self.amcv2, "--no-preferences", command, self.folder, *arguments]
        done = subprocess.run(words, capture_output=True, text=True, errors="replace")
        if done.returncode:
            message = done.stderr.split("amcv2: ")[-1].strip()
            raise Failure(f"{self.folder.name}: {command}: {message[:300]}")
        return json.loads(done.stdout) if done.stdout.strip() else None

    def rows(self, database, sql):
        connection = sqlite3.connect(self.folder / "data" / f"{database}.sqlite")
        try:
            return connection.execute(sql).fetchall()
        finally:
            connection.close()

    def boxes(self):
        """Corners in points, by sheet, page, question, answer and role."""
        sql = """SELECT b.student, b.page, q.name, b.answer, b.role, p.dpi,
                        b.xmin, b.xmax, b.ymin, b.ymax
                 FROM layout_box b JOIN layout_question q USING (question)
                 JOIN layout_page p ON p.student = b.student AND p.page = b.page"""
        return {row[:5]: [72 * x / row[5] for x in row[6:]] for row in self.rows("layout", sql)}

    def pages(self):
        return sorted(self.rows("layout", "SELECT student, page FROM layout_page"))

    def words(self):
        """The words of the subject, with what touches them. An indent is not a word."""
        subject = self.folder / "DOC-sujet.pdf"
        done = subprocess.run(["pdftotext", "-enc", "UTF-8", "-nopgbrk", subject, "-"], capture_output=True)
        text = unicodedata.normalize("NFKC", done.stdout.decode(errors="replace").replace("\u2060", ""))
        # Hyphens at the end of a line, and the narrow spaces of French.
        text = re.sub(r"-\n(?=[a-zà-ÿ])| +(?=[;!?])", "", text)
        words = re.sub(r"[^\w:;!?()=]+", " ", text).split()
        # LaTeX draws the marks of the corners with this letter.
        return Counter(word for word in words if word != "y")

    def strategies(self):
        sql = """SELECT q.title, a.answer, a.correct, a.strategy, q2.type, q2.strategy
                 FROM scoring_answer a JOIN scoring_title q USING (question)
                 JOIN scoring_question q2 ON q2.question = a.question AND q2.student = a.student
                 WHERE a.student = (SELECT min(student) FROM scoring_answer)"""
        rounded = lambda text: re.sub(r"numval=[-0-9.e]+", lambda n: f"numval={float(n[0][7:]):.12e}", text)
        rows = [(*row[:3], rounded(row[3]), row[4], rounded(row[5])) for row in self.rows("scoring", sql)]
        return sorted(rows, key=str)

    def marks(self):
        sql = """SELECT s.student, t.title, s.score, s.max
                 FROM scoring_score s JOIN scoring_title t USING (question)"""
        scores = sorted(self.rows("scoring", sql), key=str)
        return scores, sorted(self.rows("scoring", "SELECT student, mark FROM scoring_mark"))

    def scan(self, ticked):
        """Images of the pages where these boxes are ticked, neither straight nor clean."""
        import numpy
        from PIL import Image, ImageDraw, ImageFilter

        scans = self.folder / "simulated"
        scans.mkdir()
        subject = self.folder / "DOC-sujet.pdf"
        words = ["pdftoppm", "-r", str(DPI), "-gray", subject, scans / "page"]
        subprocess.run(words, check=True)
        images = sorted(scans.glob("page-*.pgm"), key=lambda p: int(p.stem.split("-")[1]))
        sql = "SELECT student, page, checksum FROM layout_page ORDER BY student, page"
        read = {(s, p) for s, p, *_ in self.boxes()}
        sheets = [(s, p) for s, p, _ in self.rows("layout", sql)]
        if len(images) != len(sheets):
            raise Failure(f"{len(images)} pages in the PDF file, {len(sheets)} in the layout")
        files = []
        for path, sheet in zip(images, sheets):
            if sheet not in read:
                continue
            noise = random.Random(str(sheet))
            image = Image.open(path).convert("L")
            draw = ImageDraw.Draw(image)
            for (student, page, name, answer, role), corners in self.boxes().items():
                if (student, page) != sheet or role != 1 or not ticked(student, name, answer):
                    continue
                x0, x1, y0, y1 = (x * DPI / 72 for x in corners)
                for i in range(11):
                    y = y0 + (y1 - y0) * i / 10
                    line = [x0 + noise.uniform(-1, 3), y, x1 + noise.uniform(-3, 1), y + noise.uniform(-3, 3)]
                    draw.line(line, fill=40, width=3)
            shift = noise.randint(-9, 9), noise.randint(-9, 9)
            image = image.rotate(noise.uniform(-1.5, 1.5), Image.BICUBIC, fillcolor=250, translate=shift)
            pixels = numpy.asarray(image.filter(ImageFilter.GaussianBlur(0.6)), float)
            grain = numpy.random.default_rng(noise.randint(0, 2**32)).normal(0, 8, pixels.shape)
            file = scans / f"scan-{sheet[0]}-{sheet[1]}.jpg"
            Image.fromarray(numpy.clip(pixels + grain, 0, 255).astype("uint8")).save(file, quality=75)
            files.append(file)
        return files


def ticked(student, name, answer):
    """About one box out of three, always the same ones."""
    text = f"{student}/{name}/{answer}"
    return hashlib.sha256(text.encode()).digest()[0] < 85


def compare(source, arguments, work):
    text = source.read_text(errors="replace")
    options = {
        "filter": "plain" if source.suffix == ".txt" else "",
        "engine": engine(text),
        "sheets": arguments.sheets or "",
    }
    projects = []
    for kind in ("original", "typst"):
        folder = work / kind
        shutil.copytree(source.parent, folder, ignore=shutil.ignore_patterns("data", "*.typ"))
        projects.append(Project(arguments.amcv2, folder, source.name, options))
    original, typst = projects
    original.run("prepare", "--allow-commands", "--individual-solution")
    converted = typst.run("convert", "--allow-commands")
    options |= {"filter": "typst"}
    typst = Project(arguments.amcv2, typst.folder, Path(converted["source"]).name, options)
    typst.run("prepare", "--individual-solution")

    count = lambda project: len({sheet for sheet, _ in project.pages()})
    if arguments.sheets and count(original) != count(typst):
        # The LaTeX source makes this number of sheets for each student, or each subject.
        return compare(source, argparse.Namespace(**{**vars(arguments), "sheets": None}), work / "again")

    differences = []
    first, second = original.boxes(), typst.boxes()
    if original.pages() != typst.pages():
        differences.append(f"{len(original.pages())} pages, {len(typst.pages())} in Typst")
    if first.keys() != second.keys():
        only = len(first.keys() - second.keys()), len(second.keys() - first.keys())
        differences.append(f"{only[0]} boxes only in the original, {only[1]} only in Typst")
    gaps = [max(map(abs, map(float.__sub__, first[k], second[k]))) for k in first.keys() & second.keys()]
    notes = converted["notes"]
    words = original.words(), typst.words()
    lost, added = words[0] - words[1], words[1] - words[0]
    line = f"{len(first)} boxes, {statistics.median(gaps or [0]):.1f} pt apart (at most {max(gaps, default=0):.1f})"
    line += f", {len(notes)} notes" if notes else ""
    if arguments.marks:
        for project in projects[0], typst:
            if scans := project.scan(ticked):
                project.run("capture", "--photocopied", "false", *scans)
            project.run("update-strategy", *(["--allow-commands"] if project is original else []))
            project.run("mark")
        if original.strategies() != typst.strategies():
            differences.append("not the same strategies")
        scores, others = original.marks(), typst.marks()
        wrong = sum(a != b for a, b in zip(scores[0], others[0])) + abs(len(scores[0]) - len(others[0]))
        if scores != others:
            differences.append(f"{wrong} scores out of {len(scores[0])} differ")
        line += f", {len(scores[1])} marks"
    for name, others in ("lost", lost), ("added", added):
        if others:
            line += f", {others.total()} words {name} ({' '.join(list(others)[:12])})"
    return differences, line


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--amcv2", default="target/release/amcv2")
    parser.add_argument("--marks", action="store_true")
    parser.add_argument("--sheets", type=int, help="number of sheets, instead of that of the source")
    parser.add_argument("--keep", type=Path, help="folder where the projects stay")
    parser.add_argument("sources", nargs="+", type=Path)
    arguments = parser.parse_args()
    arguments.amcv2 = Path(arguments.amcv2).resolve()

    def one(source):
        name = "/".join(source.resolve().parts[-3:])
        with tempfile.TemporaryDirectory() as folder:
            if arguments.keep:
                folder = arguments.keep / name.replace("/", "~")
                shutil.rmtree(folder, ignore_errors=True)
                folder.mkdir(parents=True)
            try:
                return name, *compare(source, arguments, Path(folder))
            except Failure as failure:
                return name, None, str(failure)

    same = 0
    with ThreadPoolExecutor(4) as threads:
        for name, differences, line in threads.map(one, arguments.sources):
            state = "FAILED" if differences is None else "DIFFERENT" if differences else "same"
            same += state == "same"
            print(f"{state:9} {name}: {line}", *(differences or []), sep="; ", flush=True)
    print(f"{same} the same out of {len(arguments.sources)}")


if __name__ == "__main__":
    main()
