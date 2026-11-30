"""Generate the MIT-licensed short-loca boundary fixture with FontTools 4.68.0."""

from pathlib import Path
from unittest.mock import patch

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.ttLib.woff2 import WOFF2Writer


def polygon(points):
    pen = TTGlyphPen(None)
    if points:
        pen.moveTo(points[0])
        for point in points[1:]:
            pen.lineTo(point)
        pen.closePath()
    return pen.glyph()


def main():
    square = polygon([(0, 0), (64, 0), (64, 64), (0, 64)])
    triangle = polygon([(0, 0), (64, 0), (0, 64)])
    glyphs = {".notdef": polygon([])}
    glyphs.update({f"s{i}": square for i in range(5955)})
    glyphs.update({f"t{i}": triangle for i in range(3)})
    font = FontBuilder(1000, isTTF=True)
    font.setupGlyphOrder(list(glyphs))
    font.setupCharacterMap({65: "s0", 66: "t2"})
    font.setupGlyf(glyphs)
    font.setupHorizontalMetrics(dict.fromkeys(glyphs, (128, 0)))
    font.setupHorizontalHeader(ascent=800, descent=-200)
    font.setupNameTable({"familyName": "Short Loca Boundary", "styleName": "Regular"})
    font.setupOS2()
    font.setupPost(keepGlyphNames=False)
    font.font["head"].created = font.font["head"].modified = 3800000000
    font.font.recalcTimestamp = False
    font.font.flavor = "woff2"
    dest = Path(__file__).resolve().parents[1] / "tests/fixtures/short-loca-max.woff2"

    # Select word alignment instead of FontTools' legacy four-byte compatibility
    # padding. FontTools performs all table transforms, compression and assembly.
    normalise = WOFF2Writer._normaliseGlyfAndLoca
    with patch.object(
        WOFF2Writer, "_normaliseGlyfAndLoca", lambda self, padding: normalise(self, 2)
    ):
        font.save(dest)

    with TTFont(dest) as decoded:
        entry = decoded.reader.tables["glyf"]
        assert entry.transformed
        stream = decoded.reader.transformBuffer.getbuffer()
        assert stream[entry.offset + 6 : entry.offset + 8] == b"\x00\x00"
        assert decoded["head"].indexToLocFormat == 0
        assert decoded["loca"].locations[-1] == 2 * 65535


if __name__ == "__main__":
    main()
