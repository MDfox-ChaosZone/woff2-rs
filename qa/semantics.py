"""Compare restored sfnt structure and drawings at fixed axis locations."""

from fontTools.pens.recordingPen import RecordingPen
from fontTools.ttLib import TTFont


def verify(source, restored):
    with TTFont(source) as a, TTFont(restored, checkChecksums=2) as b:
        assert a.sfntVersion == b.sfntVersion
        assert a.getGlyphOrder() == b.getGlyphOrder()
        assert a.getBestCmap() == b.getBestCmap()
        assert a["hmtx"].metrics == b["hmtx"].metrics
        assert set(b.reader.keys()) == set(a.reader.keys()) - {"DSIG"}
        for tag in set(b.reader.keys()) - {"head", "loca", "glyf", "hmtx"}:
            assert a.reader[tag] == b.reader[tag], tag
        # CFF charstrings, variation and layout tables were compared verbatim.
        # For rebuilt TrueType outlines compare control points, instructions,
        # composite references, metrics, and point flags for every glyph.
        if "glyf" in a:
            ga, gb = a["glyf"], b["glyf"]
            for name in a.getGlyphOrder():
                left, right = ga[name], gb[name]
                assert left.numberOfContours == right.numberOfContours, name
                if left.numberOfContours:
                    assert (left.xMin, left.yMin, left.xMax, left.yMax) == (
                        right.xMin,
                        right.yMin,
                        right.xMax,
                        right.yMax,
                    ), name
                    assert left.getCoordinates(ga) == right.getCoordinates(gb), name
                    if left.isComposite():
                        assert [vars(c) for c in left.components] == [
                            vars(c) for c in right.components
                        ], name
                lp, rp = getattr(left, "program", None), getattr(right, "program", None)
                assert (lp.getBytecode() if lp else b"") == (
                    rp.getBytecode() if rp else b""
                ), name
        if "fvar" in a:
            axes = a["fvar"].axes
            for location in (
                {axis.axisTag: getattr(axis, v) for axis in axes}
                for v in ("defaultValue", "minValue", "maxValue")
            ):
                ag, bg = (
                    a.getGlyphSet(location=location),
                    b.getGlyphSet(location=location),
                )
                names = a.getGlyphOrder()
                for name in names[:: max(1, len(names) // 64)]:
                    x, y = RecordingPen(), RecordingPen()
                    ag[name].draw(x)
                    bg[name].draw(y)
                    assert x.value == y.value, (name, location)
        # Materialize every table to trigger SFNT checksum verification.
        for tag in b.reader.tables:
            b.reader[tag]


if __name__ == "__main__":
    from corpus import DATA, FONTS, ROOT

    for name in FONTS:
        for impl in ("from-rust", "from-google"):
            verify(DATA / name, ROOT / "target/cross" / impl / name)
        print(name, flush=True)
