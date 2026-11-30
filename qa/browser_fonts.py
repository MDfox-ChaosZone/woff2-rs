"""Load all Rust-encoded corpus fonts via CSS and verify a mapped glyph's advance."""

import functools
import threading
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer

from corpus import DATA, FONTS, ROOT
from fontTools.ttLib import TTFont
from playwright.sync_api import sync_playwright


def main():
    directory = ROOT / "target"
    handler = functools.partial(SimpleHTTPRequestHandler, directory=str(directory))
    with (
        ThreadingHTTPServer(("127.0.0.1", 0), handler) as server,
        sync_playwright() as pw,
    ):
        worker = threading.Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            for engine in (pw.chromium, pw.firefox):
                browser = engine.launch()
                try:
                    page = browser.new_page()
                    page.goto(f"http://127.0.0.1:{server.server_port}/")
                    for name in FONTS:
                        source = DATA / name
                        char = "中" if name.startswith("Noto") else "A"
                        with TTFont(source) as font:
                            assert ord(char) in font.getBestCmap()
                        face = source.stem
                        compressed = source.with_suffix(".woff2").name
                        page.add_style_tag(
                            content=f"""
                            @font-face {{font-family:"Original{face}";src:url("/corpus/{source.name}");}}
                            @font-face {{font-family:"Encoded{face}";src:url("/cross/rust/{compressed}") format("woff2");}}
                        """
                        )
                        widths = page.evaluate(
                            """async ([face, char]) => {
                            const ctx = document.createElement("canvas").getContext("2d");
                            const widths = [];
                            for (const prefix of ["Original", "Encoded"]) {
                                const descriptor = '128px "' + prefix + face + '"';
                                const loaded = await document.fonts.load(descriptor, char);
                                if (loaded.length !== 1 || loaded[0].status !== "loaded") throw Error(face);
                                ctx.font = descriptor;
                                widths.push(ctx.measureText(char).width);
                            }
                            return widths;
                        }""",
                            [face, char],
                        )
                        assert abs(widths[0] - widths[1]) < 0.1, (name, widths)
                        print(engine.name, browser.version, name, char, flush=True)
                finally:
                    browser.close()
        finally:
            server.shutdown()
            worker.join()


if __name__ == "__main__":
    main()
