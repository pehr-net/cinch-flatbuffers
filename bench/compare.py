#!/usr/bin/env python3
"""Run compare.cinch's executable and report each library's median per workload.

The program times cinch-flatbuffers and Google's Rust runtime in its own process, each
around one call per workload and round (compare.cinch). This runs it, drops its first round
as warm-up, and prints every library's median time per workload and its ratio to
cinch-flatbuffers'. The libraries must give the same answer, or the run fails.

Reconnaissance: one machine, one shape of data (the example monster).

Usage: compare.py COMPARE_EXE
"""

import statistics
import subprocess
import sys

OURS = "cinch-flatbuffers"


def main():
    exe = sys.argv[1]
    out = subprocess.run([exe], capture_output=True, text=True, check=False)
    if out.returncode:
        sys.exit(f"{exe} exited {out.returncode}: {out.stderr.strip()[-400:]}")
    times, answers, seen = {}, {}, set()
    for line in out.stdout.splitlines():
        workload, name, ns, answer = line.split()
        answers.setdefault(workload, set()).add(int(answer))
        if (workload, name) in seen:  # the first round warms up
            times.setdefault(workload, {}).setdefault(name, []).append(int(ns) / 1e6)
        seen.add((workload, name))
    wrong = {w: a for w, a in answers.items() if len(a) != 1}
    if wrong:
        sys.exit(f"the libraries disagree: {wrong}\n{out.stdout}")
    print(f"{'workload':9} {'library':18} {'median ms':>10} {'x ' + OURS:>20}  answer")
    for workload, libraries in times.items():
        medians = {n: statistics.median(t) for n, t in libraries.items()}
        for name, ms in medians.items():
            ratio = ms / medians[OURS]
            print(f"{workload:9} {name:18} {ms:10.2f} {ratio:20.2f}  {next(iter(answers[workload]))}", flush=True)


if __name__ == "__main__":
    main()
