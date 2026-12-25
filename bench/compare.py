#!/usr/bin/env python3
"""Run compare.cinch's executable, report each library's median per workload, and write the record.

The program times cinch-flatbuffers and Google's Rust and Python runtimes in its own process,
each around one call per workload and round (compare.cinch). This launches it 10 times, the
method's independent unit (portbench/README.md, "Integrity"), drops each launch's
first round as warm-up, and prints every library's median time per workload and its ratio to
cinch-flatbuffers'. The libraries must give the same answer, or the run fails.

With --record, it also writes the run's record (portbench/README.md): the
context and every measured round of every library. bench/record.py is a copy of
portbench/record.py; portbench/render.py makes the report and the README's speed
section from the record.

Usage: compare.py COMPARE_EXE [--launches N] [--rounds N] [--record PATH --machine NAME [--host NAME]
                               --compiler-tree DIR [--patches DIR] [--port-commit C] --opt N --lto KIND]
"""

import argparse
import os
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))  # python3 -I leaves the script's own directory off the path
import record  # noqa: E402 - bench/record.py, beside this file
OURS = "cinch-flatbuffers"
WARMUP = 1
# Separate launches of the program are the method's independent unit
# (portbench/README.md, "Integrity").
LAUNCHES = 10
# Which input each library's read trusts. In read-verified both verify the whole buffer first. In
# read-unverified cinch-flatbuffers still proves every load in bounds, so it reads any buffer safely;
# Rust's `root_unchecked` and Python's package trust it. checks.json lists what each one checks.
INPUTS = {"read-verified": {OURS: "verified", "flatbuffers-rs": "verified"},
          "read-unverified": {OURS: "verified", "flatbuffers-rs": "trusted", "flatbuffers-py": "trusted"}}


def implementations():
    # The route's crates build in routes/crates' profile, competitors among them. Python's
    # package is Ubuntu's, whose build flags we do not record.
    route = record.cargo_profile(HERE.parent / "routes" / "crates" / "Cargo.toml")
    return {
        OURS: {"role": "cinch", "package": OURS, "version": None, "build": {"opt_level": 2, "lto": "thin"}},
        "flatbuffers-rs": {"role": "rust", "package": "flatbuffers", "build": route,
                           "version": record.crate_version(HERE.parent / "routes" / "crates" / "Cargo.lock", "flatbuffers"),
                           "via": "cinch-bindings' crates route, a call per pass or build: "
                                  "competitors' verified_work (root::<Monster>), work (root_unchecked) and example_monster"},
        "flatbuffers-py": {"role": "python", "package": "flatbuffers", "version": record.dist_version("flatbuffers"),
                           "via": "cinch-bindings' pypi route, call by call: the package's Table and Builder, "
                                  "as flatc --python's code calls them"},
    }


def launch(exe, rounds, n):
    """The measured samples of one launch of the program, numbered `n`, each named as
    portbench's record.py takes them, and the answers each workload gave."""
    env = {**os.environ, **({"PORTBENCH_ROUNDS": str(rounds)} if rounds else {})}
    out = subprocess.run([exe], capture_output=True, text=True, check=False, env=env)
    if out.returncode:
        sys.exit(f"{exe} exited {out.returncode}: {out.stderr.strip()[-400:]}")
    answers, counts, samples = {}, {}, []
    for line in out.stdout.splitlines():
        workload, name, ns, thread, process, cpu0, cpu1, answer = line.split()
        answers.setdefault(workload, set()).add(int(answer))
        rnd = counts.get((workload, name), 0) - WARMUP
        counts[(workload, name)] = rnd + WARMUP + 1
        if rnd >= 0:  # each launch's first round warms up
            samples.append({"case": workload, "implementation": name, "round": rnd, "ns": int(ns),
                            "answer": int(answer), "cpu_time": int(thread), "process_cpu_time": int(process),
                            "cpus": (int(cpu0), int(cpu1)), "launch": n})
    wrong = {w: a for w, a in answers.items() if len(a) != 1}
    if wrong:
        sys.exit(f"the libraries disagree: {wrong}\n{out.stdout}")
    return samples, answers


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("exe")
    ap.add_argument("--record", type=Path, help="write the run's record here")
    ap.add_argument("--machine", help="the VM's name")
    ap.add_argument("--host", help="the physical machine the VM runs on, which the VM cannot see")
    ap.add_argument("--launches", type=int, default=LAUNCHES, help=f"times the program is launched (default {LAUNCHES})")
    ap.add_argument("--rounds", type=int, help="rounds per launch, the warm-up included (default: compare.cinch's 21)")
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
            "portbench's clocks (clocks.rs) around one call: CLOCK_MONOTONIC as real_time, the calling "
            "thread's CPU time as cpu_time, the process's as process_cpu_time",
            port_commit=args.port_commit, host=args.host,
            upstreams=record.upstreams(HERE.parent / "upstream.json"),
            notes="read-verified: 200,000 passes over the example monster, alternating its plain and size-prefixed "
                  "buffers, the ones this library's builder wrote, each pass verifying the whole buffer and then "
                  "reading; the answer sums the fields read. read-unverified: the same passes without the verifier. build: "
                  "20,000 example monsters, alternating plain and size-prefixed, each in a new builder; the "
                  "answer sums their lengths and every byte of one more of each kind.")
    samples, answers = [], {}
    for n in range(args.launches):
        got, ans = launch(args.exe, args.rounds, n)
        samples += got
        for w, a in ans.items():
            answers.setdefault(w, set()).update(a)
    wrong = {w: a for w, a in answers.items() if len(a) != 1}
    if wrong:
        sys.exit(f"the launches disagree: {wrong}")
    print(f"{'workload':15} {'library':18} {'median ms':>10} {'x ' + OURS:>20}  answer")
    for workload in answers:
        names = dict.fromkeys(s["implementation"] for s in samples if s["case"] == workload)
        medians = {n: statistics.median(s["ns"] / 1e6 for s in samples
                                        if s["case"] == workload and s["implementation"] == n) for n in names}
        for name, ms in medians.items():
            ratio = ms / medians[OURS]
            print(f"{workload:15} {name:18} {ms:10.2f} {ratio:20.2f}  {next(iter(answers[workload]))}", flush=True)
    if args.record:
        rounds = 1 + max(s["round"] for s in samples)
        record.write(args.record, ctx, samples, rounds, INPUTS)
        print(f"record: {args.record}", flush=True)


if __name__ == "__main__":
    main()
