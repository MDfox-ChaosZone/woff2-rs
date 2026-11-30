"""Google encode -> Rust decode and Rust encode -> Google decode."""

import subprocess
import sys
from pathlib import Path

from corpus import DATA, FONTS, ROOT, fetch
from semantics import verify


def main(google):
    fetch()
    rust = (
        ROOT
        / "target/release/examples"
        / ("convert.exe" if sys.platform == "win32" else "convert")
    )
    work = ROOT / "target/cross"
    for name in FONTS:
        source = DATA / name
        for first in ("rust", "google"):
            compressed = work / first / source.with_suffix(".woff2").name
            restored = work / ("from-" + first) / name
            for p in (compressed, restored):
                p.parent.mkdir(parents=True, exist_ok=True)

            def convert(tool, src, dst):
                args = (
                    [rust, src, dst]
                    if tool == "rust"
                    else [google, "--existing", "overwrite", "-o", dst.parent, src]
                )
                subprocess.run(args, check=True, stdout=subprocess.DEVNULL)

            convert(first, source, compressed)
            convert("google" if first == "rust" else "rust", compressed, restored)
            verify(source, restored)
        print(name, flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
