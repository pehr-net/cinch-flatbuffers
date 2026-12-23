"""Each bench's median seconds from steps/bench.sh's times file (`NAME SECONDS EXIT` per run)."""
import statistics
import sys

runs = {}
with open(sys.argv[1]) as f:
    for line in f:
        name, secs, code = line.split()
        runs.setdefault(name, []).append((float(secs), code))
for name, rs in runs.items():
    bad = sorted({c for _, c in rs if c != '0'})
    times = ' '.join(f'{s:.2f}' for s, _ in rs)
    median = statistics.median(s for s, _ in rs)
    print(f"{name}: median {median:.2f} s ({times})" + (f", WRONG SUM, exit {bad}" if bad else ""))
