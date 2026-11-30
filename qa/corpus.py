"""Fetch the release corpus into target/, verifying the frozen content hashes."""

import hashlib
from pathlib import Path
from urllib.parse import quote
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / "target" / "corpus"
FONTS = {
    "Abel.ttf": (
        "google/fonts",
        "7ff85c87f93ea6cca5f41c69f2e4edcb90240f26",
        "ofl/abel/Abel-Regular.ttf",
    ),
    "SourceCodePro.otf": (
        "adobe-fonts/source-code-pro",
        "803b7e23ec97ae58b6232ea76519a76d428ba268",
        "OTF/SourceCodePro-Regular.otf",
    ),
    "Recursive.ttf": (
        "google/fonts",
        "5026800714d07231937d92eb4cceabf06e05d74e",
        "ofl/recursive/Recursive[CASL,CRSV,MONO,slnt,wght].ttf",
    ),
    "SourceSerif.otf": (
        "adobe-fonts/source-serif",
        "80d3f8894c09c937bebfa9011247d2e1c79fd6f4",
        "VAR/SourceSerif4Variable-Roman.otf",
    ),
    "NotoSansCJKsc.otf": (
        "notofonts/noto-cjk",
        "f8d157532fbfaeda587e826d4cd5b21a49186f7c",
        "Sans/OTF/SimplifiedChinese/NotoSansCJKsc-Regular.otf",
    ),
}


def fetch():
    DATA.mkdir(parents=True, exist_ok=True)
    manifest = Path(__file__).with_name("SHA256SUMS")
    expected = dict(line.split()[::-1] for line in manifest.read_text().splitlines())
    if expected.keys() != FONTS.keys():
        raise ValueError("Corpus manifest and sample list disagree")
    for name, (repo, revision, path) in FONTS.items():
        dest = DATA / name
        if not dest.exists():
            url = f"https://raw.githubusercontent.com/{repo}/{revision}/{quote(path)}"
            with urlopen(
                Request(url, headers={"User-Agent": "woff2-rs-conformance"}),
                timeout=120,
            ) as response:
                data = response.read()
            dest.write_bytes(data)
        digest = hashlib.sha256(dest.read_bytes()).hexdigest()
        if expected[name] != digest:
            raise ValueError(f"Hash mismatch for {name}")
        print(digest, name, flush=True)


if __name__ == "__main__":
    fetch()
