#!/usr/bin/env python3
"""Compare two release builds of Karel on Linux with GNU time."""

import argparse
import json
import pathlib
import random
import statistics
import subprocess
import tempfile
import time

PROGRAMS = {
    "parameters": """public class Methods extends Karel {
    private int increment(int value) {
        int next = value + 1;
        return next;
    }
    public void run() {
        int total = 0;
        for (int i = 0; i < 80000; i++) {
            total = (total + increment(i)) % 1000;
        }
        if (total > 0) putBeeper();
    }
}""",
    "conditions": """public class Conditions extends Karel {
    public void run() {
        for (int i = 0; i < 100000; i++) {
            if (frontIsBlocked()) turnLeft();
        }
    }
}""",
    "turns": """public class Turns extends Karel {
    private void rotate() { turnLeft(); }
    public void run() {
        for (int i = 0; i < 100000; i++) rotate();
    }
}""",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=pathlib.Path)
    parser.add_argument("current", type=pathlib.Path)
    parser.add_argument("--suite", type=pathlib.Path)
    parser.add_argument("--runs", type=int, default=15)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")

    binaries = [args.baseline.resolve(), args.current.resolve()]
    randomizer = random.Random(42)
    with tempfile.TemporaryDirectory() as directory:
        temp = pathlib.Path(directory)
        cases = {}
        for name, source in PROGRAMS.items():
            path = temp / f"{name}.java"
            path.write_text(source, encoding="utf-8")
            cases[name] = path
        if args.suite:
            for name in ("output", "diagnostics"):
                cases[f"profile-{name}"] = (
                    args.suite / "cases" / "karel" / name / "program.java"
                ).resolve()

        for name, source in cases.items():
            samples = [[], []]
            expected = None
            for trial in range(args.runs + 1):
                order = [0, 1]
                randomizer.shuffle(order)
                for index in order:
                    options = (
                        [] if name.startswith("profile-")
                        else ["--size", "2", "2", "--seed", "42"]
                    )
                    command = [
                        "/usr/bin/time", "-f", "%M", "-o", str(temp / "rss"),
                        str(binaries[index]), str(source), *options,
                    ]
                    start = time.perf_counter_ns()
                    process = subprocess.run(command, capture_output=True)
                    elapsed = (time.perf_counter_ns() - start) / 1_000_000
                    rss = int((temp / "rss").read_text().splitlines()[-1])
                    expected_code = 1 if name == "profile-diagnostics" else 0
                    if process.returncode != expected_code:
                        raise RuntimeError(
                            f"{name}: unexpected exit {process.returncode}: {process.stderr!r}"
                        )
                    result = (process.returncode, process.stdout, process.stderr)
                    if expected is None:
                        expected = result
                    elif result != expected:
                        raise RuntimeError(f"{name}: outputs differ")
                    if trial:
                        samples[index].append((elapsed, rss))
            report = [
                {
                    "median_ms": round(statistics.median(t for t, _ in sample), 2),
                    "median_peak_kib": statistics.median(r for _, r in sample),
                }
                for sample in samples
            ]
            print(name, json.dumps({"baseline": report[0], "current": report[1]}))


if __name__ == "__main__":
    main()
