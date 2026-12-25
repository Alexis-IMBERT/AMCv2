"""Copy the site to a folder, with the download links of the last release.

    python3 tools/site.py FOLDER [RELEASES.json]

In the pages, `data-file="dmg"` marks a link to the file with this extension,
`data-size="dmg"` a place for its size and `data-version` one for the version.
The releases are read from GitHub, or from a file with the same JSON. The last
release that has all the files is used: a new one has none until its installers
are built.
"""

import json
import os
import re
import shutil
import sys
import urllib.request
from pathlib import Path

SITE = Path(__file__).parent.parent / "site"
RELEASES = "https://api.github.com/repos/Alexis-IMBERT/AMCv2/releases"


def read_releases() -> list[dict]:
    if len(sys.argv) > 2:
        return json.loads(Path(sys.argv[2]).read_text())
    request = urllib.request.Request(RELEASES)
    if token := os.environ.get("GH_TOKEN"):
        request.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)


def files(release: dict, kinds: set[str]) -> dict[str, dict] | None:
    """The file of each kind, or None if one is missing."""
    found = {}
    for kind in kinds:
        named = [
            asset
            for asset in release["assets"]
            if asset["name"].endswith(f".{kind}") and asset["state"] == "uploaded"
        ]
        if len(named) != 1:
            return None
        found[kind] = named[0]
    return found


def fill(page: str, version: str, assets: dict[str, dict], french: bool) -> str:
    def link(match: re.Match) -> str:
        return f'data-file="{match[1]}" href="{assets[match[1]]["browser_download_url"]}"'

    def size(match: re.Match) -> str:
        megabytes = max(1, round(assets[match[1]]["size"] / 1e6))
        unit = "Mo" if french else "MB"
        return f'data-size="{match[1]}">{megabytes}\N{NO-BREAK SPACE}{unit}<'

    page = re.sub(r'data-file="(\w+)"\s+href="[^"]*"', link, page)
    page = re.sub(r'data-size="(\w+)"><', size, page)
    return page.replace("data-version><", f"data-version>{version}<")


def main() -> None:
    target = Path(sys.argv[1])
    pages = {path: path.read_text() for path in SITE.rglob("*.html")}
    kinds = {kind for page in pages.values() for kind in re.findall(r'data-file="(\w+)"', page)}
    for release in read_releases():
        if release["draft"] or release["prerelease"]:
            continue
        if assets := files(release, kinds):
            break
    else:
        sys.exit(f"no release has all these files: {', '.join(sorted(kinds))}")

    shutil.copytree(SITE, target)
    version = release["tag_name"].removeprefix("v")
    for path, page in pages.items():
        filled = fill(page, version, assets, french='<html lang="fr">' in page)
        (target / path.relative_to(SITE)).write_text(filled)
    print(f"links of version {version}")


if __name__ == "__main__":
    main()
