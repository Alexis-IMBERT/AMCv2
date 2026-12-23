#!/usr/bin/env python3
"""Turns a data capture made by AMC into a test case for amc-omr.

    scans.py DATA SCANS OUTPUT [OPTION=VALUE...]

DATA is the `data` folder of a project after AMC-analyse, SCANS the folder of
the scans it read, as they were before. OPTION is an option of options.xml.
"""

import json
import re
import shutil
import sqlite3
import sys
from pathlib import Path

TABLES = ["page", "mark", "digit", "box", "zone"]


def rows(database, table, pages):
    cursor = database.execute(f"SELECT * FROM layout_{table} ORDER BY rowid")
    names = [column[0] for column in cursor.description]
    return names, [row for row in cursor if (row[0], row[1]) in pages]


def main(data, scans, output, *options):
    output = Path(output)
    output.mkdir(parents=True, exist_ok=True)
    layout = sqlite3.connect(Path(data) / "layout.sqlite")
    capture = sqlite3.connect(Path(data) / "capture.sqlite")

    names = {scan.name for scan in Path(scans).iterdir()}
    expected = []
    pages = set()
    for student, page, copy, src, *transform in capture.execute(
        "SELECT student,page,copy,src,a,b,c,d,e,f,mse FROM capture_page"
        " WHERE timestamp_auto>0 ORDER BY student,page,copy"
    ):
        src = src.rsplit("/", 1)[-1]
        assert src in names, src
        boxes = capture.execute(
            "SELECT id_a,id_b,total,black FROM capture_zone"
            " WHERE student=? AND page=? AND copy=? AND type=4 ORDER BY id_a,id_b",
            (student, page, copy),
        ).fetchall()
        pages.add((student, page))
        expected.append(
            {
                "scan": src,
                "student": student,
                "page": page,
                "copy": copy,
                "transform": transform,
                "boxes": boxes,
            }
        )
    failed = [src.rsplit("/", 1)[-1] for (src,) in capture.execute("SELECT filename FROM capture_failed")]

    schema = layout.execute(
        "SELECT sql FROM sqlite_master WHERE type='table' AND name IN"
        " ('layout_variables',%s)" % ",".join(f"'layout_{table}'" for table in TABLES)
    )
    lines = [re.sub(r"\s+", " ", sql) + ";" for (sql,) in schema]
    lines.append("INSERT INTO layout_variables (name,value) VALUES ('version','12');")
    for table in TABLES:
        columns, values = rows(layout, table, pages)
        for row in values:
            numbers = ",".join(
                "NULL" if value is None else repr(value) for value in row
            )
            lines.append(f"INSERT INTO layout_{table} ({','.join(columns)}) VALUES ({numbers});")
    (output / "layout.sql").write_text("\n".join(lines) + "\n")

    case = {
        "options": dict(option.split("=", 1) for option in options),
        "pages": expected,
        "failed": sorted(failed),
    }
    text = json.dumps(case, indent=1)
    # One line per box and per transform.
    text = re.sub(r"\[\s+(-?[\d.e-]+(?:,\s+-?[\d.e-]+)*)\s+\]", lambda m: "[" + re.sub(r"\s+", "", m[1]) + "]", text)
    (output / "expected.json").write_text(text + "\n")
    for scan in sorted(names):
        shutil.copy(Path(scans) / scan, output / scan)


if __name__ == "__main__":
    main(*sys.argv[1:])
