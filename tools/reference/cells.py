"""Liste les cellules d'un tableur ODS : feuille, ligne, colonne, contenu.

Les titres des colonnes (ligne 3) sont omis : AMC ne traduit pas les siens.
"""

import re
import sys
import zipfile
from xml.etree import ElementTree

OFFICE = "{urn:oasis:names:tc:opendocument:xmlns:office:1.0}"
TABLE = "{urn:oasis:names:tc:opendocument:xmlns:table:1.0}"


def content(cell):
    if formula := cell.get(TABLE + "formula"):
        return re.sub("^(oooc|of):", "", formula)
    text = "".join(cell.itertext())
    if cell.get(OFFICE + "value-type") in ("float", "percentage"):
        value = cell.get(OFFICE + "value") or text
        return f"{float(value):.6f}" if value else ""
    return text


root = ElementTree.fromstring(zipfile.ZipFile(sys.argv[1]).read("content.xml"))
for number, table in enumerate(root.iter(TABLE + "table")):
    y = 0
    for row in table.iter(TABLE + "table-row"):
        x = 0
        for cell in row:
            if (text := content(cell)) and (number, y) != (0, 2):
                print(table.get(TABLE + "name"), y, x, text, sep="|")
            x += int(cell.get(TABLE + "number-columns-repeated", 1))
        y += int(row.get(TABLE + "number-rows-repeated", 1))
