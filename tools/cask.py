"""Write the cask that installs a version with Homebrew.

    python3 tools/cask.py TAG SHA256SUMS.txt > amcv2.rb
"""

import re
import sys
from pathlib import Path

FILE = "AMCv2-macos-universal.dmg"
CASK = """\
cask "amcv2" do
  version "{version}"
  sha256 "{checksum}"

  url "https://github.com/Alexis-IMBERT/AMCv2/releases/download/v#{{version}}/{file}"
  name "AMCv2"
  desc "Multiple choice exams with automated marking"
  homepage "https://github.com/Alexis-IMBERT/AMCv2"

  depends_on :macos

  app "AMCv2.app"

  zap trash: [
    "~/Library/Caches/io.github.alexis-imbert.amcv2",
    "~/Library/Logs/io.github.alexis-imbert.amcv2",
    "~/Library/WebKit/io.github.alexis-imbert.amcv2",
  ]

  caveats <<~EOS
    Apple has not checked this application: macOS blocks it the first time. Open it
    once, then choose "Open Anyway" in System Settings > Privacy & Security.
  EOS
end
"""


def main() -> None:
    tag, sums = sys.argv[1], Path(sys.argv[2]).read_text()
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        sys.exit(f"{tag} is not the tag of a version")
    found = re.findall(rf"^([0-9a-f]{{64}}) [ *]{re.escape(FILE)}$", sums, re.MULTILINE)
    if len(found) != 1:
        sys.exit(f"no checksum for {FILE}")
    print(CASK.format(version=tag[1:], checksum=found[0], file=FILE), end="")


if __name__ == "__main__":
    main()
