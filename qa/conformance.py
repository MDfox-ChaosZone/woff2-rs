"""Exercise the W3C generators at a fixed revision; list all applied expectations."""

import contextlib
import io
import json
import os
import runpy
import struct
import subprocess
import sys
from pathlib import Path
from urllib.request import urlopen

from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.sfnt import calcChecksum
from semantics import verify

ROOT = Path(__file__).resolve().parents[1]
SUITE = ROOT / "target/woff2-tests"
REV = "dd31222b7fde98552efa3b2d56fb3f4bd2554e4a"
PUBLISHED_ALT255_SHA256 = (
    "78d178289158e87029969e58f5acea93a29b84ba0598de8a46d165728dc8de86"
)
OUT = ROOT / "target/conformance"
BINARY = (
    Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    / "release/examples"
    / ("convert.exe" if sys.platform == "win32" else "convert")
)


def run(input_path, output):
    return (
        subprocess.run(
            [BINARY, input_path, output], capture_output=True, check=False
        ).returncode
        == 0
    )


def validate(path):
    with TTFont(path, checkChecksums=2) as font:
        for tag in font.reader.tables:
            font.reader[tag]
        assert font.getGlyphOrder()
    assert calcChecksum(path.read_bytes()) == 0xB1B0AFBA, "whole font checksum"


def check_auth(name, source):
    dst = OUT / (name + ".woff2")
    ok = run(source, dst)
    if name == "tabledata-transform-glyf-004":
        assert not ok, "nonzero bounding box on empty glyph"
        return
    assert ok, "encode failed"
    with TTFont(dst) as font:
        entries = font.reader.tables
        assert "DSIG" not in entries and font["head"].flags & 2048
        if "knowntags" in name:
            from fontTools.ttLib.woff2 import woff2KnownTags

            for tag, entry in entries.items():
                assert entry.flags & 63 == (
                    woff2KnownTags.index(tag) if tag in woff2KnownTags else 63
                )
        if "transform-glyf" in name:
            entry = entries["glyf"]
            assert entry.transformed
            payload = font.reader.transformBuffer.getvalue()[
                entry.offset : entry.offset + entry.length
            ]
            _, opts, count, _, *sizes = struct.unpack_from(">4H7I", payload)
            start = 36 + sum(sizes[:5])
            bitmap_len = ((count + 31) // 32) * 4
            bitmap = payload[start : start + bitmap_len]
            if name.endswith(("001", "005")):
                assert not any(bitmap)
            if name.endswith(("002", "003")):
                assert any(bitmap)
            if name.endswith("006"):
                assert opts & 1
            if name.endswith("007"):
                assert not opts & 1
        if "transform-hmtx" in name:
            entry = entries["hmtx"]
            assert (
                entry.transformed
                and font.reader.transformBuffer.getvalue()[entry.offset] == 3
            )
    restored = OUT / (name + source.suffix)
    assert run(dst, restored)
    verify(source, restored)


def check_bundled_fonts():
    for name in ("Abel-Regular.ttf", "SourceCodePro-Regular.otf"):
        source = ROOT / "tests/fixtures" / name
        compressed = OUT / (name + ".woff2")
        restored = OUT / name
        if not run(source, compressed) or not run(compressed, restored):
            raise AssertionError(f"Round trip failed for {name}")
        verify(source, restored)
        with TTFont(source) as original, TTFont(restored) as decoded:
            left, right = original.getGlyphSet(), decoded.getGlyphSet()
            for glyph in original.getGlyphOrder():
                a, b = BoundsPen(left), BoundsPen(right)
                left[glyph].draw(a)
                right[glyph].draw(b)
                assert a.bounds == b.bounds, (name, glyph, a.bounds, b.bounds)
            print(name, len(left), "glyph bounds checked")


def main():
    if not SUITE.exists():
        subprocess.run(
            ["git", "clone", "https://github.com/w3c/woff2-tests", SUITE], check=True
        )
        subprocess.run(["git", "-C", SUITE, "checkout", "--detach", REV], check=True)
    assert (
        subprocess.check_output(
            ["git", "-C", SUITE, "rev-parse", "HEAD"], text=True
        ).strip()
        == REV
    )
    generators = SUITE / "generators"
    sys.path.insert(0, str(generators))
    OUT.mkdir(parents=True, exist_ok=True)
    check_bundled_fonts()
    report = {}
    for suite in ("AuthoringTool", "Decoder", "UserAgent"):
        with contextlib.redirect_stdout(io.StringIO()):
            registry = runpy.run_path(
                str(generators / (suite + "TestCaseGenerator.py"))
            )["testRegistry"]
        folder = (
            SUITE / suite / "WOFF2" / "support"
            if suite == "UserAgent"
            else SUITE / suite / "Tests" / "xhtml1"
        )
        by_stem = {}
        for path in folder.rglob("*"):
            if path.suffix in (".woff2", ".otf", ".ttf", ".ttc", ".otc"):
                by_stem.setdefault(path.stem, {})[path.suffix] = path
        for group in registry.values():
            for case in group:
                name = case["identifier"]
                key = suite + "/" + name
                files = by_stem.get(name, {})
                try:
                    if suite == "AuthoringTool":
                        if ".ttc" in files or ".otc" in files:
                            report[key] = "collection"
                            continue
                        check_auth(name, files.get(".ttf") or files[".otf"])
                    else:
                        path = files.get(".woff2")
                        if path is None:
                            report[key] = "browser interaction"
                            continue
                        if path.read_bytes()[4:8] == b"ttcf":
                            report[key] = "collection"
                            continue
                        if (
                            suite == "UserAgent"
                            and name == "datatypes-alt-255uint16-001"
                        ):
                            # With FontTools 4.68 and 4.69 the generator emits two surplus hmtx
                            # bytes. Run the actual published positive fixture and keep
                            # the malformed generated variant as a separate negative.
                            import hashlib

                            try:
                                TTFont(path)["hmtx"]
                            except Exception as err:
                                if "too much 'hmtx' table data" not in str(err):
                                    raise
                                assert not run(path, OUT / "surplus-hmtx.sfnt")
                                report["regression/surplus-hmtx"] = "pass"
                            revision = "aa0e935e5389b71bea747de185b88f5a99c6d838"
                            path = OUT / "published-alt255.woff2"
                            if not path.exists():
                                url = f"https://raw.githubusercontent.com/web-platform-tests/wpt/{revision}/css/WOFF2/support/{name}.woff2"
                                with urlopen(url, timeout=60) as reply:
                                    path.write_bytes(reply.read())
                            assert (
                                hashlib.sha256(path.read_bytes()).hexdigest()
                                == PUBLISHED_ALT255_SHA256
                            )
                        result = OUT / (name + ".sfnt")
                        success = run(path, result)
                        if suite == "UserAgent":
                            expected = case["sfntExpectation"]
                            if expected is None:
                                report[key] = "metadata display"
                                continue
                            assert success == expected, (
                                f"expected decode {expected}, got {success}"
                            )
                        else:
                            assert success, "decode failed"
                            validate(result)
                            ref = files.get(".ttf") or files.get(".otf")
                            if ref:
                                verify(ref, result)
                    report[key] = "pass"
                except Exception as error:  # noqa: BLE001 -- record every failed case before exiting
                    report[key] = "FAIL " + repr(error)
                    print(key, report[key], flush=True)
    (OUT / "report.json").write_text(json.dumps(report, indent=2))
    from collections import Counter

    print(Counter(v.split()[0] for v in report.values()))
    return any(v.startswith("FAIL") for v in report.values())


if __name__ == "__main__":
    sys.exit(main())
