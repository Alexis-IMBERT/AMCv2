"""Write latest.json, that the application reads to find a new version.

    python3 tools/updates.py TAG FOLDER

FOLDER has the files of the release and the signatures made by `tauri signer
sign`, which end with `.sig`. Without any signature, no file is given: the
application then only says that there is a new version.
"""

import base64
import json
import sys
from datetime import UTC, datetime
from pathlib import Path

CONFIGURATION = Path(__file__).parent.parent / "app/src-tauri/tauri.conf.json"
RELEASES = "https://github.com/Alexis-IMBERT/AMCv2/releases/download"
FILES = {
    "darwin-aarch64": "AMCv2-macos-universal.app.tar.gz",
    "darwin-x86_64": "AMCv2-macos-universal.app.tar.gz",
    "linux-x86_64": "AMCv2-linux-x86_64.AppImage",
    "windows-x86_64": "AMCv2-windows-x64-setup.exe",
}


def key_number(encoded: str) -> bytes:
    """Number of the pair of keys, in a public key or a signature of minisign."""
    lines = base64.b64decode(encoded).decode().splitlines()
    return base64.b64decode(lines[1])[2:10]


def main() -> None:
    tag, folder = sys.argv[1], Path(sys.argv[2])
    version = tag.removeprefix("v")
    public = json.loads(CONFIGURATION.read_text())["plugins"]["updater"]["pubkey"]
    platforms = {}
    # If only some of them are missing, the first one that is stops the program.
    if any(folder.glob("*.sig")):
        for platform, name in FILES.items():
            signature = (folder / f"{name}.sig").read_text().strip()
            # Otherwise the applications that are installed would refuse the file.
            if key_number(signature) != key_number(public):
                sys.exit(f"{name} is not signed with the key of tauri.conf.json")
            if f"version:{version}" not in base64.b64decode(signature).decode().split():
                sys.exit(f"the signature of {name} is not for the version {version}")
            platforms[platform] = {
                "url": f"{RELEASES}/{tag}/{name}",
                "signature": signature,
            }
    latest = {
        "version": version,
        "pub_date": datetime.now(UTC).isoformat(timespec="seconds"),
        "platforms": platforms,
    }
    (folder / "latest.json").write_text(json.dumps(latest, indent=2) + "\n")


if __name__ == "__main__":
    main()
