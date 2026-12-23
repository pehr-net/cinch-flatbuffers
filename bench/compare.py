#!/usr/bin/env python3
"""Run compare.cinch's executable, report each library's median per workload, and write the record.

The program times cinch-flatbuffers and Google's Rust and Python runtimes in its own process,
each around one call per workload and round (compare.cinch). This runs it, drops its first
round as warm-up, and prints every library's median time per workload and its ratio to
cinch-flatbuffers'. The libraries must give the same answer, or the run fails.

With --record, it also writes the run's record (portbench/README.md): the
context and every measured round of every library. bench/record.py is a copy of the maintainers' tooling's
portbench/record.py; portbench/render.py makes the report and the README's speed
section from the record.

Usage: compare.py COMPARE_EXE [--record PATH --machine NAME --compiler-tree DIR [--patches DIR]
                               [--port-commit C] --opt N --lto KIND]
"""

import argparse
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))  # python3 -I leaves the script's own directory off the path
import record  # noqa: E402 - bench/record.py, beside this file
OURS = "cinch-flatbuffers"
WARMUP = 1
# Which input each library's read trusts: cinch-flatbuffers proves every read in bounds and
# Google's Rust runtime verifies the buffer whole first (`root::<Monster>`), so both read any
# buffer safely; Python's package has no verifier, so its read trusts the buffer, as does the
# Rust shim's (`root_unchecked`).
INPUTS = {"read": {OURS: "verified", "flatbuffers-rs": "verified", "flatbuffers-py": "trusted",
                   "flatbuffers-rs-shim": "trusted", "flatbuffers-py-shim": "trusted"}}


def implementations():
    rs = record.crate_version(HERE.parent / "routes" / "crates" / "Cargo.lock", "flatbuffers")
    py = record.dist_version("flatbuffers")
    return {
        OURS: {"role": "cinch", "package": OURS, "version": None},
        "flatbuffers-rs": {"role": "rust", "package": "flatbuffers", "version": rs,
                           "via": "cinch-bindings' crates route, a call per pass or build: "
                                  "competitors' verified_work (root::<Monster>) and example_monster"},
        "flatbuffers-py": {"role": "python", "package": "flatbuffers", "version": py,
                           "via": "cinch-bindings' pypi route, call by call: the package's Table and Builder, "
                                  "as flatc --python's code calls them"},
        "flatbuffers-rs-shim": {"role": "rust", "package": "flatbuffers", "version": rs, "variant": "shim",
                                "via": "competitors' C ABI (cmp_flatbuffers_rs_*), the loop inside, root_unchecked"},
        "flatbuffers-py-shim": {"role": "python", "package": "flatbuffers", "version": py, "variant": "shim",
                                "via": "competitors' C ABI, CPython embedded by pyo3, the loop inside"},
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("exe")
    ap.add_argument("--record", type=Path, help="write the run's record here")
    ap.add_argument("--machine", help="the VM's name")
    ap.add_argument("--compiler-tree", help="the Stage 3 tree compare.cinch was built with")
    ap.add_argument("--patches", help="the directory of patches that tree was built with")
    ap.add_argument("--port-commit", help="the port's commit, as the workstation read it")
    ap.add_argument("--opt", type=int, default=2)
    ap.add_argument("--lto", default="thin")
    args = ap.parse_args()
    if args.record:
        ctx = record.context(
            OURS, args.machine, args.exe, record.compiler(args.compiler_tree, args.patches),
            {"opt": args.opt, "lto": args.lto, "driver": "cinch-project"}, implementations(), WARMUP,
            "the Cinch runtime's monotonic clock (cinch_clock_monotonic_ns) around one call",
            port_commit=args.port_commit,
            upstreams=record.upstreams(HERE.parent / "upstream.json"),
            notes="read: 200,000 passes over the example monster, alternating its plain and size-prefixed "
                  "buffers, the ones this library's builder wrote; the answer sums the fields read. build: "
                  "20,000 example monsters, alternating plain and size-prefixed, each in a new builder; the "
                  "answer sums their lengths and every byte of one more of each kind.")
    out = subprocess.run([args.exe], capture_output=True, text=True, check=False)
    if out.returncode:
        sys.exit(f"{args.exe} exited {out.returncode}: {out.stderr.strip()[-400:]}")
    times, answers, counts, samples = {}, {}, {}, []
    for line in out.stdout.splitlines():
        workload, name, ns, answer = line.split()
        answers.setdefault(workload, set()).add(int(answer))
        rnd = counts.get((workload, name), 0) - WARMUP
        counts[(workload, name)] = rnd + WARMUP + 1
        if rnd >= 0:  # the first round warms up
            times.setdefault(workload, {}).setdefault(name, []).append(int(ns) / 1e6)
            samples.append((workload, name, rnd, int(ns), int(answer)))
    wrong = {w: a for w, a in answers.items() if len(a) != 1}
    if wrong:
        sys.exit(f"the libraries disagree: {wrong}\n{out.stdout}")
    print(f"{'workload':9} {'library':20} {'median ms':>10} {'x ' + OURS:>20}  answer")
    for workload, libraries in times.items():
        medians = {n: statistics.median(t) for n, t in libraries.items()}
        for name, ms in medians.items():
            ratio = ms / medians[OURS]
            print(f"{workload:9} {name:20} {ms:10.2f} {ratio:20.2f}  {next(iter(answers[workload]))}", flush=True)
    if args.record:
        rounds = max(counts.values()) - WARMUP
        record.write(args.record, ctx, samples, rounds, INPUTS)
        print(f"record: {args.record}", flush=True)


if __name__ == "__main__":
    main()
