# cinch-flatbuffers

A FlatBuffers runtime in Cinch: a builder that writes the
bytes the reference builders write, and, to come, a reader and a verifier driven by a
schema given as data. It ports the Rust runtime (google/flatbuffers v26.12.11,
`rust/flatbuffers/`, Apache-2.0) and its test suite, so whether this library is right is
answered by the same tests the Rust crate passes.

Why it exists: Arrow's IPC metadata is FlatBuffers. cinch-arrow carries a reader and
writer for Arrow's own tables only (`arrow/flatbuf.cinch` there, no verifier, no vtable
sharing); if this library holds up, cinch-arrow can take it whole and Cinch gains a general
FlatBuffers runtime. Until then the two stay separate, and this one is written to be
byte-compatible with every other FlatBuffers implementation, not only with Arrow's use.

No code is generated: FlatBuffers' usual path is `flatc` emitting accessors per schema,
which this repository does not take. A table is read and verified through a schema value
(fields, their types and offsets) the program builds or loads.

## What works

| Part | State | Tests |
| --- | --- | --- |
| Builder: scalars, structs, strings, shared strings, vectors, tables, vtable sharing, `finish` with identifier and size prefix, `force-defaults` | Written | The Rust suite's 30 byte-layout tests (`tests/layout.cinch`) byte for byte; its 4 vtable-sharing tests (`tests/dedup.cinch`) |
| Reader: scalars, tables by vtable slot, strings, vectors, root, identifier | Written | The Rust suite's monster check on the C++ and Python gold buffers and on our builder's monster, plain and size-prefixed (`tests/read.cinch`) |
| Verifier, schema as data: Rust's checks, limits, defaults and error variants | Written | The Rust suite's four verifier tests (every one-byte mutation of the example, too many tables, apparent size, depth) at the same thresholds, the gold buffers, and one test per error kind the Rust tests do not reach (`tests/verify.cinch`) |
| Round-trip fuzzing with a seeded generator | Next | The Rust suite's `roundtrip_*` groups |
| Vectors of unions, nested flatbuffers, fixed-size arrays in the verifier | Not yet | |

51 tests, all passing on the VM at `--opt-level` 0 and 2.

A schema is a value: each table lists its fields (name, id, type, required), a type is a
scalar or struct of so many bytes, a string, a table by index, a vector of one of those, or
a union with its table alternatives. `tests/verify.cinch` writes Monster's schema that way.

## Working here

- **Cinch runs only on the VM.** `cincha.test`, which the maintainers' tooling builds and
  owns, contains Cinch, its compiler and anything they do. This repository never installs,
  builds or runs Cinch on the workstation; the maintainers' runner ships the files the runner's configuration
  names to the VM over ssh and runs `cinch` there in the sandbox cinch-arrow defines (no
  network, writes only its build and work directories).

  ```
  runner                      # the test suite, exit 0 when every test passed
  runner --opt-level 2        # the same, optimised
  runner -- check main.cinch  # any cinch command, in the shipped tree
  ```

- **A proof must not cost speed.** `bench-unchecked.cinch` runs a table-reading workload
  on the shipped reader (`I64` positions, each read checks its own bound);
  `bench-proved.cinch` runs the same workload on `bench/proved-read`, whose every load is
  proved in bounds over `Nat` and allocates nothing. Both exit 0 only when 2M passes sum
  as they should. The shipped reader moves to the proved form when the two run within
  noise of each other on the compiler we use; a compiler patch is measured on both
  (cinch-arrow's `upstream/README.md`, "Rules for a compiler patch").

  ```
  runner --bench              # both, 5 interleaved rounds, medians
  runner --bench --patched    # with cinch-arrow's patched compiler
  ```

  2026-12-20, `--opt-level 2`: pinned compiler, unchecked 0.89 s, proved 0.90 s; patched
  (cinch-arrow patches 0001 to 0005), unchecked 0.42 s, proved 0.55 s. The same proved
  reader text ran in 0.37 s inside a program that also carried a `Nat`-position reader
  (commit fa5600a's tree), so under whole-program lowering its speed depends on the rest
  of the program; the cause is not yet found.
- **Port, don't invent.** Each test keeps its Rust name in its outcome, so a failure here
  names the Rust test to read. Byte expectations are copied from the Rust source; when one
  fails, check the transcription against the Rust comments first (they split a 4-byte
  offset into "offset" and "padding" pairs).
- **Friction goes to cinch-arrow's log.** Anything about Cinch itself that slowed this
  work (a rule learnt by compiling, a doc that misled) is recorded in cinch-arrow's
  README "Friction log", which collects feedback for Cinch's onboarding in one place.
- **Licence.** None chosen yet for this repository's own code; the gold files and the
  ported test expectations are Apache-2.0 ([gold/README.md](gold/README.md)).

## Layout

| Path | What |
| --- | --- |
| `flatbuffers/` | The library: `build` (the builder), `read` (the reader), `verify` (the verifier), `error` (what can go wrong) |
| `tests/` | The ported suite, one module per Rust test group, and `check` (outcomes, comparisons) |
| `main.cinch` | Runs every test module. At the root, because the module root is the entry file's directory |
| `gold/` | Buffers the C++ and Python builders wrote, and their schema |
| `scratch/` | A run's leavings, ignored by git |
