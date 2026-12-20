# cinch-flatbuffers

A FlatBuffers runtime in Cinch: a builder that writes the
bytes the reference builders write, a reader whose every byte access the checker proves in
bounds, and a verifier driven by a schema given as data. It ports the Rust runtime (google/flatbuffers v26.12.11,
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
| Reader: scalars, tables by field id, strings, vectors, root, identifier; every access proved in bounds | Written | The Rust suite's monster check on the C++ and Python gold buffers and on our builder's monster, plain and size-prefixed (`tests/read.cinch`) |
| Verifier, schema as data: Rust's checks, limits, defaults and error variants | Written | The Rust suite's four verifier tests (every one-byte mutation of the example, too many tables, apparent size, depth) at the same thresholds, the gold buffers, and one test per error kind the Rust tests do not reach (`tests/verify.cinch`) |
| Round-trip fuzzing with a seeded generator | Next | The Rust suite's `roundtrip_*` groups |
| Vectors of unions, nested flatbuffers, fixed-size arrays in the verifier | Not yet | |

51 tests, all passing on the VM at `--opt-level` 0 and 2.

A schema is a value: each table lists its fields (name, id, type, required), a type is a
scalar or struct of so many bytes, a string, a table by index, a vector of one of those, or
a union with its table alternatives. `tests/verify.cinch` writes Monster's schema that way.

## What is proved, and what is tested

Cinch checks proofs as part of compiling, so some of this library's correctness is proved
rather than tested. Today that covers the reader (`flatbuffers/read`):

| Claim | How |
| --- | --- |
| No read outside the buffer | The loads take their bound as a precondition (`(p + 4 <= bytes-len b) =>`); every other read gets it from one `decide`, and a short buffer is an `FbError`, never a default |
| A loop over a vector checks nothing per element | `elem-u8` and `elem-u32` need the whole vector's bound and `i < n`; the checker derives each element's bound from them |
| A `u16` keeps both its bytes | `join16-low`, `join16-high`, by `bv_decide` |
| Two fields never share a vtable slot | `slots-distinct`, by `omega` |
| The loads and element reads neither allocate nor recurse | `#[no-alloc]`, `#[recursion("none")]`, verified and listed in `build/main.manifest.json` |
| Signed values are the bits read | The language's own `wrapping-u16-to-i16` and kin; no sign extension of ours |
| Every function terminates | The checker, with a measure where recursion is not structural |

The proofs are not vacuous: a read one byte late, a vector bound one byte short, a check
one byte short, the high byte shifted by 7 and a false slot claim are each refused, with
the unmet obligation or a counterexample (2026-12-20, on the VM).

What stays tested: that the values read are the values written (the builder writes into
mutable bytes, and Cinch drops a proof's facts across a mutation), that the verifier's
acceptance implies every read succeeds, and the builder and verifier themselves, which
still work on `I64` positions with checks at run time.

The cost: reading the whole example monster 200,000 times takes 0.74 s against 0.54 s with
the reader this replaced (`--opt-level 2`, best of three about the same), most likely the
`Result` each read returns; not yet measured apart.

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
