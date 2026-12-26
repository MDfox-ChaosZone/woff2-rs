"""Compare two release builds of the convert example under the same host load."""

import argparse
import hashlib
import json
import statistics
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory

from benchmark import measure


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("font", type=Path)
    parser.add_argument("--runs", type=int, default=4)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    with args.font.open("rb") as source:
        if source.read(4) not in (b"OTTO", b"true", b"\x00\x01\x00\x00"):
            parser.error("expected a single sfnt font")

    programs = {"baseline": args.baseline.resolve(), "candidate": args.candidate.resolve()}
    samples = {name: [] for name in programs}
    digest = None
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        # Run each pair together and alternate start order. Exclude the warm-up.
        for i in range(args.runs + 1):
            outputs = {name: Path(tmp) / f"{name}-{i}.woff2" for name in programs}
            order = reversed(programs) if i % 2 else programs
            jobs = {
                name: pool.submit(
                    measure, [programs[name], args.font, outputs[name]], include_cpu=True
                )
                for name in order
            }
            results = {name: job.result() for name, job in jobs.items()}
            for name, path in outputs.items():
                with path.open("rb") as f:
                    current = hashlib.file_digest(f, "sha256").hexdigest()
                if digest is not None and current != digest:
                    raise SystemExit(f"WOFF2 bytes differ for {name} in pair {i}")
                digest = current
                path.unlink()
                if i:
                    samples[name].append(results[name])

    medians = {
        name: {key: statistics.median(r[key] for r in rows) for key in rows[0]}
        for name, rows in samples.items()
    }
    print(json.dumps({"sha256": digest, "medians": medians, "pairs": samples}, indent=2))


if __name__ == "__main__":
    main()
