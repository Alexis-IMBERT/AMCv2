#!/usr/bin/env python3
"""Records what AMC reads from the files that LaTeX writes with a subject.

    latex.py CASE

CASE is a folder with either `subject.tex`, compiled by AMC, or `subject.xy`.
The files written by LaTeX and `expected.json`, the content of the databases,
are added to it. AMC must be installed in /usr/lib/AMC.
"""

import json
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

PERL = Path("/usr/lib/AMC/perl")
# They depend on the time or on the folder.
IGNORED = {"layout_source"}


def tables(database):
    connection = sqlite3.connect(database)
    names = connection.execute("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
    return {
        name: connection.execute(f"SELECT * FROM {name} ORDER BY rowid").fetchall()
        for (name,) in names.fetchall()
        if name not in IGNORED
    }


def run(script, *arguments):
    command = ["perl", PERL / script, *arguments]
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL)


def main(case):
    case = Path(case)
    with tempfile.TemporaryDirectory() as project:
        project = Path(project)
        data = project / "data"
        data.mkdir()
        if (case / "subject.tex").exists():
            shutil.copy(case / "subject.tex", project)
            for mode, results in {
                "s[sc]": {"DOC-calage.xy": "subject.xy", "amc-compiled.amc": "catalog.amc"},
                "k": {"amc-compiled.xy": "solutions.xy"},
                "b": {"amc-compiled.amc": "strategy.amc"},
            }.items():
                run(
                    "AMC-prepare.pl", "--with", "pdflatex", "--filter", "latex",
                    "--mode", mode, "--n-copies", "2", "--data", data,
                    "--prefix", f"{project}/DOC-" if mode == "s[sc]" else f"{project}/",
                    "--source", project / "subject.tex", "--project-dir", project,
                )  # fmt: skip
                for source, name in results.items():
                    shutil.copy(project / source, case / name)
        run(
            "AMC-meptex.pl", "--store-defects",
            "--src", case / "subject.xy", "--data", data, "--project-dir", project,
        )  # fmt: skip
        expected = tables(data / "layout.sqlite")
        if (case / "strategy.amc").exists():
            expected |= tables(data / "scoring.sqlite")
    lines = [
        f"{json.dumps(name)}: [\n  " + ",\n  ".join(map(json.dumps, rows)) + "\n]"
        if rows
        else f"{json.dumps(name)}: []"
        for name, rows in expected.items()
    ]
    (case / "expected.json").write_text("{\n" + ",\n".join(lines) + "\n}\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
