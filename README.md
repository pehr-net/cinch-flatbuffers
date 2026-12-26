# cinch-flatbuffers

A FlatBuffers runtime in Cinch: a builder that writes the
bytes the reference builders write, and a reader and a verifier driven by a schema given
as data. It ports the Rust runtime (google/flatbuffers v26.12.11 at 2dd7856f4,
`rust/flatbuffers/`, Apache-2.0) and its test suite, so whether this library is right is
answered by the same tests the Rust crate passes. It is one of the Cinch Ports
([cinch-ports](https://github.com/pehr-net/cinch-ports)).

**Status: working, before a first public release.** Reading, building and verifying are built,
and pass the Rust runtime's own tests and a conformance run judged by Google's Rust runtime
("Conformance"). Proved, on inputs of any kind: every load the checked reader makes is inside
the buffer, and reading and verifying always end ("What is
proved, and what is tested"). Tested and not proved: that the
verifier accepts exactly what Rust's does, and that what the builder writes is right. Verifying
can also be called from Rust and Python. Not here: generated accessors, and 64-bit offsets. It is slower than
Google's Rust library: in a short trial, about 5 to 7 times for reading and 11 times for building ("Speed").

**An independent port, owned by Pehr Anderson, in deference to the upstream authors.** It
is not affiliated with or endorsed by Google, the FlatBuffers project or the Cinch project.
FlatBuffers' format, its schema compiler `flatc` and its Rust runtime are authoritative:
where this port disagrees with them, the bug is ours. The design and the tests it follows
are the FlatBuffers authors' work, credited as such.

Why it exists: Arrow's IPC metadata is FlatBuffers, and cinch-arrow reads and writes it
through this library. cinch-arrow declares it as a Cinch package dependency
(`[[dependencies]]` in its `package.toml`, pinned to a release), gives Arrow's `.fbs`
tables as schema values (`arrow/metadata.cinch` there), verifies every footer and message
header before reading it, as arrow-rs does, and builds its metadata with this builder. The
library is written to the FlatBuffers format rather than to Arrow's use, so what it writes
is what every other implementation writes and reads, and any other Cinch program can take
it the same way.

No code is generated: FlatBuffers' usual path is `flatc` emitting accessors per schema,
which this repository does not take. A table is read and verified through a schema value
(fields, their types and offsets) the program builds or loads.

## What works

| Part | State | Tests |
| --- | --- | --- |
| Builder: scalars, structs, strings, shared strings, vectors, tables, vtable sharing, `finish` with identifier and size prefix, `force-defaults` | Written | The Rust suite's 30 byte-layout tests (`tests/layout.cinch`) byte for byte; its 4 vtable-sharing tests (`tests/dedup.cinch`) |
| Reader: scalars, tables by vtable slot, strings, vectors, root, identifier | Written | The Rust suite's monster check on the C++ and Python gold buffers and on our builder's monster, plain and size-prefixed (`tests/read.cinch`) |
| Verifier, schema as data: Rust's checks, limits, defaults and error variants | Written | The Rust suite's four verifier tests (every one-byte mutation of the example, too many tables, apparent size, depth) at the same thresholds, the gold buffers, and one test per error kind the Rust tests do not reach (`tests/verify.cinch`) |
| Round trips of random monsters, every field of the schema | Written | `conformance.cinch`, judged by Google's Rust runtime ("Conformance") |
| Vectors of unions in the verifier, for the variants that are tables | Written | The C++ runtime's rules, which Rust does not support: its `union_vector.fbs` tables, unequal and missing vectors, an element outside the buffer (`tests/verify.cinch`) |
| Fixed-size arrays | Covered by `FStruct` | `flatc` allows one only inside a struct, whose bytes are checked as one |
| Nested flatbuffers in the verifier | As bytes only, as in Rust | Verify the bytes by themselves before reading them as a buffer |

58 tests, all passing on Cinch dd48b4847, on the seed compiler and on Stage 3 at `--opt 2` with a
2 MiB stack.

**Fault in v0.1.0 and v0.1.1: verify a buffer from outside before you read strings from it.** There,
reading a string (`string-at`, `get-string`) from a damaged buffer that nobody verified can ask for
up to 4 GiB of memory. 0.1.2 checks the string's length first, and one that does not fit gives
`None`. `verify` never had the fault.

**Fault in v0.1.2 and on `main`: `verify-walk` can run out of stack on a long string.** A program
built by Stage 3 stops with `cinch: exhausted: stack` when `verify-walk`, in `flatbuffers/view`,
reads one that is too long for its stack. For strings over 8,000 bytes on a 2 MiB stack, or over 4
million on the default of 1 GiB, use `verify`, then the accessors of `flatbuffers/read`. Its byte
loop passed at 8,000 bytes and stopped at 16,000 on 2 MiB; on the default, a near copy of it passed
at 4,096,000 and stopped at 8,192,000. Vectors of bytes go through the same loop and weren't tried.
`verify` passed at 32,768,000 bytes on 2 MiB. Rust and Python programs don't reach `verify-walk`.

A schema is a value: each table lists its fields (name, id, type, required), a type is a
scalar or struct of so many bytes, a string, a table by index, a vector of one of those, or
a union with its table alternatives. `tests/verify.cinch` writes Monster's schema that way.

## Called from Rust and Python

One export, `verify(buffer, schema)`, checks that a buffer from outside is a well-formed
FlatBuffer of a schema in FlatBuffers' own binary form, the `.bfbs` file `flatc --binary
--schema` writes. It returns nothing, or an error whose code says why the buffer was refused;
[docs/package-readme.md](docs/package-readme.md), what a user of the packages reads, lists the
codes. The wheel and the crate are built, installed and called by one step, which publishes
nothing:

```
run.py exports
```

It passes its 15 cases from both languages, with one answer and no memory left behind
(2026-12-25, `conformance/routes/result.json`): two of Google's gold buffers accepted, eight
damaged ones refused with codes 1 to 7, two unusable schemas refused with 13, and three inputs of
1 to 1.6 MB accepted: a message of 125,000 tables, a schema of 135,000 tables and a table of 135,000
fields, and a schema whose 125,000 fields name one union of 125,000 variants.

- Codes 8 to 10, the limits, have no case here; `tests/verify.cinch` meets each limit.
- The proofs below cover the verifier and not `flatbuffers/schema`, which reads the `.bfbs`
  file. Give it schemas you trust: a hostile schema can cost time. A table and a union's variant are
  found by walking a list, so a schema of a megabyte can make each step of a check a long one
  (from the source, not measured). That it does not use up the stack or the memory is tested on
  the three long cases above, on a 2 MiB stack, and not proved.
- The two libraries offer much this package does not: building, reading fields, and accessors
  generated from a schema.

## What is proved, and what is tested

The 58 tests check behaviour on the inputs they run. On top of them, the checker proves 16
laws about the builder's and the reader's arithmetic for every 64-bit input their
hypotheses allow (`proof` blocks at the end of `flatbuffers/build.cinch`, checked by `bv_decide` on every build). A proof runs nothing, so
it costs no speed. The functions the laws name are the ones the code calls, not copies.

| Law | What it guarantees |
| --- | --- |
| `pad-aligns`, `pad-not-negative`, `pad-below-alignment`, `pad-none-when-aligned` | For any power-of-two alignment, the padding `align` writes brings the bytes written to a multiple of it. It is never negative, is less than the alignment, and is nothing when the bytes are already aligned |
| `u16-bytes-round-trip` | The two bytes `store-scalar` writes for a `u16` join back, as `load-u16` reads them, to its low 16 bits |
| `sign-extend-i32-keeps-bits`, `-at-least-min`, `-below-max` | The builder's 32-bit sign extension keeps the bits and gives a value in the `i32` range |
| `field-slots-distinct` | Two field ids a vtable can hold never share a slot |
| `sign-extends-agree` | The reader's 32-bit sign extension is the builder's |
| `i8-round-trip`, `i16-round-trip`, `i32-round-trip` | A signed value stored as its low bits reads back as itself |
| `offset-reaches-target` | An offset `push-offset` writes (the root, offset fields, vectors of offsets) leads the reader to its target, whenever it fits a `u32` |
| `entry-reaches-field` | A vtable entry `write-fields` writes leads `field-pos` to the field, whenever it fits a `u16` |
| `soffset-reaches-vtable` | The signed offset `end-table` writes leads `field-pos` to the table's vtable, before or after it, whenever it fits an `i32` |

Each law is refused when its conclusion is made false, and when its hypotheses are removed,
so none holds vacuously and none of its conditions is decoration. Still tested, not
proved: that a value stored as `n` bytes loads back as its low `n` bits (that step goes
through `Bytes`); that vector elements do not overlap (a law over `size * i` needs 64-bit
multiplication, which `bv_decide` refuses); and the builder's and verifier's control flow.

Cost, 2026-12-20, `--opt-level 2`: the reader bench runs as before (pinned compiler 0.83 s;
the Cinch Patch Series' patches 0001 to 0005, the series that day, 0.45 s), and 200,000 monster
builds take 1.68 s pinned and 1.45 s with those patches, before and after alike. To be proved, the code says `le-i64` where it said `<=`, `id + id` where it
said `2 * id`, and calls eight small helpers (`pad-for`, `byte0`, `byte1`, `join2`, `abs-of`,
`offset-to`, and in the reader `target-of`, `vtable-at`) where it wrote their arithmetic
inline.

### Reading a verified buffer through proved loads

`flatbuffers/view` reads a buffer with every load proved in bounds. It checks each object
once, on entry: a table's soffset and vtable, a string's length and bytes, a vector's
extent. The check returns a handle, a value of an indexed type (`Tab n`, for a buffer of
`n` bytes) whose fields carry the object's extent as a proof, so each load inside the
object discharges its precondition from the handle and needs no guard of its own. The spec
the handles state, apart from any guard: `w` bytes at position `p` lie inside a buffer of
`n` bytes when `p + w <= n`, in `Nat`, so no step can wrap. `verify-walk` runs `verify`
and then reads every field the schema names.

What is proved, and what is only tested, is port.json's claim for the proof-set key
`parser/verify-implies-safe-read`, marked partial:

- **Proved:** every load `flatbuffers/view` makes is in bounds. Stage 3 discharges each load
  as it builds `proofs/check/verify-implies-safe-read.cinch`.
  It holds on a buffer nobody verified, and on one written to after it was verified: each
  object's check reads the buffer as it stands, and a buffer's length never changes.
- **Not stated:** that a caller verified the buffer first. A call to a function of ours gives
  no fact when tested in an `if` (Cinch's reference 06), and a precondition naming one is
  refused with `unknown name` errors on dd48b4847 (`proofs/probes/accept-nat-if.cinch`). Safety does
  not rest on it, as above; what verifying first adds is that the walk is not cut short.
- **Tested, not proved:** that no per-object check in the view fails on a buffer `verify`
  accepted. The facts `verify` establishes stay inside its loop and do not reach its caller.
  `tests/view.cinch` reads the gold buffers, tables shared many times over, and the example
  monster and a vector of unions with every one-byte mutation of each that verifies, and
  asserts that each is read whole. Proving it would take an
  invariant carried through `verify`'s tail-recursive loop, which the prover cannot state
  yet (a gap in the prover).
- **Refused, as it must be:** the false programs in
  `proofs/false/verify-implies-safe-read/`: a vtable entry read with its bound one word too
  loose, and a table's soffset read before its one check.
- **Limits:** a nested flatbuffer is verified as a vector of bytes, as Rust does, and a
  union's variant that is not a table is passed over.

The handles stay inside `flatbuffers/view`, which exports plain-typed functions only: a
type carrying a proof cannot yet be used from another module (friction 15, Cinch patch
0056). With 0056 the view could export them, and a program could open a table once and read
its own fields under that proof, instead of asking this module to walk the whole buffer. It
would not by itself make `verify`'s acceptance imply the extents: that is the invariant above. A struct vector's elements are counted, not read: the loop that reads them would
need `w * c` facts the prover does not take (`len * size`). Each
bound is stated where it is used; a refinement alias indexed by `Nat` (`type In4 (n: Nat) =
{ p: Nat | p + 4 <= n }`) checks on 078988572 and could name them once.

`parser/terminates` is claimed in full: verifying and reading end on every input. Cinch
refuses a recursion it cannot show to end unless the function is marked `#[diverges]`, and
`proofs/check/terminates.cinch` denies that marker to everything it reaches. Offsets are
unsigned, so an object refers to itself or forward, never back; what a hostile buffer can do
is refer to one table many times. The walk counts its steps and stops with
`ApparentSizeTooLarge`, `TooManyTables` or `DepthLimitReached`.

Three effects keys are claimed over `read`, `verify`, `view`, `build` and `error`:
`effects/pure-core`, `capability-only` and `foreign-listed`. No export has an effect in its
type, none does input or output, and none reaches a C symbol outside the standard library. A
store into a `Bytes` shows in no type, so these claims say nothing of one.

What these proofs rest on, and what the library can touch or be touched by, is port.json's
`environment`, printed as two tables by `python3 -m portkit.environment` in cinch-ports. Two
answers matter most to a caller. A buffer changed after it was verified no longer has
`verify`'s verdict, though each load still stays inside it. And `flatbuffers/build` exports
`store-scalar` and `copy-bytes`, which write into the buffer they are given.

The other keys of the parser and effects templates (`portbench/proof-sets.json` in
cinch-ports) are not stated yet, and the tally counts them as unchecked: `parser/bounds`,
`no-fault`, `validator-matches-spec`, `round-trip`, `non-malleable`,
`single-fetch` and `bounded-resources`, and `effects/bounded-writes`.

## Conformance

FlatBuffers has no conformance runner, so Google's Rust runtime is the judge: the
`flatbuffers` crate at 26.12.11 with the code `flatc` generated for `monster_test.fbs`,
upstream's own, read from its source at the pin (`conformance/judge`). It sends each buffer to
`conformance.cinch`, which verifies it and, when it verifies, reads every field and builds the
monster anew. A case passes when both libraries give one verdict, a refusal being for the same
kind of fault, and when Google's runtime accepts the new buffer and reads the same monster
from it as from the first. So buffers go both ways: theirs read here, ours read there.

The judge comes from the project this library was ported from, so agreement shows that the port
is faithful to it. A mistake the two share would not show.

```
run.py fetch         # upstream's source and the judge's crates, once
run.py conformance
```

All 22,013 cases pass (2026-12-25, Cinch dd48b4847 with no patch of ours, `--opt 2`;
`conformance/result.json`):

| Buffers | Cases | Both accept | Both refuse |
| --- | --- | --- | --- |
| The monsters upstream keeps, written by its C++, Go and Python runtimes | 4 | 4 | 0 |
| Random monsters Google's runtime wrote, half with their size in front | 2,000 | 2,000 | 0 |
| Those with one to three changes, or cut short | 20,000 | 6,083 | 13,917 |
| Either side of the limits on depth, tables and size | 8 | 5 | 3 |
| A message of 125,000 tables, 1 MB | 1 | 1 | 0 |

All ten kinds of refusal occur; each limit's is met by the one buffer past it.

- Every field of `Monster` occurs in the random ones but the deprecated `friendly`, absent and
  present, with unions, nested tables, shared vtables, NaNs and infinities.
- What it leaves out: vectors of unions and 64-bit offsets, which Google's Rust runtime does
  not read either; other schemas; and our own choice of when to leave a default out, since the
  copy writes each field that was present. The test suite covers that last one and the vectors
  of unions.

## Speed

**Slower than flatbuffers-rs in every case, by a short trial.** Cinch as it is has not had a full
timing yet. The trial (2026-12-25) was of Cinch `dd48b4847` without patches, at `--opt 2`:

| case | cinch-flatbuffers takes, against flatbuffers-rs |
| --- | --- |
| verify the whole buffer, then read | about 5 times as long |
| read without the verifier | about 7 times as long |
| build | about 11 times as long |

Only the first case compares equal checks. Without the verifier, this library still checks where every
load ends, and Rust does not always. In the build, this library checks that the calls come in the right
order, and Rust does so in debug builds only. How much of the time that takes is not measured.

Preliminary: one launch of two rounds on a busy machine, too few to test whether the differences are
chance. A full record follows. The figures under "With patches of ours" are from a compiler with 13
patches of ours, and are not what plain Cinch gives.

**The older figures compared unequal reads.** In the patched records, and in an earlier trial that
found this library's read about 1.4 times faster, flatbuffers-rs verified the whole buffer on every
pass and then read it. This library only checked that each load it made was inside the buffer, and
its own verifier was not run. So those figures do not show that this library reads faster. What
flatbuffers-rs checked and this library did not:

- every offset, vtable length, and vector and string length in the message, read or not;
- alignment, UTF-8, the zero that ends a string, required fields, and that a union has both its type
  and its value;
- the limits on depth, on the number of tables, and on the bytes looked at;
- each vector index, against the vector's length.

The bench now times two reads: one where both libraries verify the whole buffer and then read, and
one where neither does. [bench/checks.json](bench/checks.json) lists what each library checks in each
case, and where in its source that was read.

Two causes of the slower read are known, by instruction counts (2026-12-24 and 2026-12-25, `--opt 2`,
not times); whether they are all of it is not:

- Plain Cinch calls a function for each scalar operation. The read takes 1,470 instructions a pass,
  and 735 when those operations are compiled in place, as in the patched compiler.
- `load-u32` takes its bound through `Nat` since 2026-12-24, after the patched records were made, so that it
  needs no patch of ours. The form before it took 19% fewer instructions for the read.

cinch-flatbuffers is timed against the libraries it competes with inside one Cinch process
(`compare.cinch`, built on Stage 3 at `--opt 2`): Google's Rust
runtime, the library it ports, and Google's Python runtime, through CPython embedded in the
same process. The program calls both the way a Rust or Python program calls this library,
through cinch-bindings' `crates` and `pypi` routes (`bench/routes.cinch`, `routes/crates`).
Each library is timed around one call per workload by portbench's clocks (wall, thread CPU and
process CPU time, `competitors/src/clocks.rs`), and all must give the same answer. A record
follows portbench's method `portbench/1` (cinch-ports' portbench/README.md, "Integrity"): 10 launches
of the program, each of 21 rounds with one warm-up, timed on one VM while its other builds
are paused:

```
run.py compare
```

`--launches N` and `--rounds N` make a shorter trial, whose record stays preliminary.

- **read-verified**: 200,000 passes over the example monster, alternating its plain and
  size-prefixed buffers. Each pass verifies the whole buffer, then reads hp, mana (its default), a
  struct field, two vector-of-struct elements and five inventory bytes
  (`bench/monster-pass.cinch`). This library calls `verify` and Rust `root::<Monster>`, over the
  same fields, and both check each vector index against the vector's length. Python's package has
  no verifier, so it is left out.
- **read-unverified**: the same passes without the verifier. This library still checks that each load
  starts and ends inside the buffer, which it cannot be asked to leave out, and so does Python. Rust's
  `root_unchecked` still checks each vector index and where each load starts, but not where every
  load ends.
- In both, every library reads the same bytes, the ones this library's builder wrote. Rust makes
  one route call per pass. Python reads through the package's `Table`, as its generated accessors
  do, one route call per accessor call.
- **build**: 20,000 example monsters, alternating plain and size-prefixed, each in a new
  builder, summing their lengths, then every byte of one more of each kind (`example-monster`
  in `tests/read.cinch`; `example_monster` in `competitors/src/lib.rs` and `py-monster` in
  `bench/routes.cinch`, call for call). Rust builds one monster per route call; Python makes
  every builder call through the route. This library and Python also check that the calls come in
  the right order (no table started inside another); Rust checks that in debug builds only, and
  this is a release build.

Rust's `Monster`, and Python's sequence of runtime calls, are written by hand as `flatc
--rust` and `flatc --python` would generate them, since this repository runs no code
generator; every call they make is the runtime's own. The Rust verifier visits the fields the
example holds, not the 50 the schema adds that it leaves out. The Python runtime is Ubuntu's
`python3-flatbuffers`, older than the 26.12.11 this repository ports and the Rust crate runs;
the record names its version.

The record of 2026-12-23T1533 also timed both runtimes through hand-written C-ABI shims, as
variants: Rust's unchecked read (`root_unchecked`) matched this library's, and Python's read
looping inside Python took about two thirds of the time of the same calls made one by one
through the route.

The newest run of Cinch without patches, rendered from the records in `bench/results/` by
`uv run ../cinch-ports/portbench/render.py .` after `run.py compare`
(cinch-ports' portbench/README.md says what a record holds and how the intervals and tests
are computed):

<!-- portbench:begin -->
<!-- DO NOT CHANGE - Autogenerated by portbench render.py. Edit the records in bench/results/ (by a bench run) instead. -->

**Not timed yet with Cinch as it is.** Every run so far was of Cinch with patches of ours that it does not have.
<!-- portbench:end -->

### With patches of ours

Nothing in this section is what Cinch gives without patches.

<!-- portbench:begin patched -->
<!-- DO NOT CHANGE - Autogenerated by portbench render.py. Edit the records in bench/results/ (by a bench run) instead. -->

Cinch was built here with patches of ours that Cinch does not have yet, so a program you build with Cinch's own `cinch build` may be slower than these figures. Patch 0011 reaches a program only through our driver, `cinch-project`, whichever compiler has it.

2026-12-23 on chatg: chatg, 12 cores (Intel(R) Core(TM) Ultra X7 358H, microcode 0x11a), a KVM guest on girdwood, kernel 7.0.0-56-generic, load 0.4, 0.2, 0.6 at the start; Cinch Stage 3 at upstream `e5cec2255` (2026-12-22), with 13 patches of ours (0001 to 0004, 0006 to 0009, 0011 to 0013, 0015, 0036); `--opt 2`, LTO thin. Milliseconds, the median of 10 launches' medians, each over 20 rounds after a warm-up; the chart shows every round and each median's 95% interval. Every implementation gave the same answer. The full report, with every run so far: [bench/report/](bench/report/README.md).

![cinch-flatbuffers against flatbuffers-rs: from 10x faster (read) to 11x slower (build) (time per call, lower is faster): read and build the FlatBuffers example message, its monster · flatbuffers/compare/2026-12-23T1650-chatg](bench/report/2026-12-23T1650-chatg.svg)

Each round is a faint dot and each median a large one with its 95% interval; the axis is logarithmic.

**read and build the FlatBuffers example message, its monster, `flatbuffers/compare/2026-12-23T1650-chatg`: time per call in milliseconds, and Cinch's time over each other's.** Cinch is faster than flatbuffers-rs in 1 of 2 cases and slower in 1; faster than flatbuffers-py in 2 of 2 cases. A time is the median of 10 launches' medians, each over 20 rounds; a ratio is each launch's median of its rounds paired, then the median over launches, and below 1 Cinch is faster.

| case: what it times | cinch-flatbuffers, ms per call | flatbuffers-rs, ms per call | Cinch / flatbuffers-rs, time ratio, below 1 = Cinch faster | flatbuffers-py, ms per call | Cinch / flatbuffers-py, time ratio, below 1 = Cinch faster |
|---|---|---|---|---|---|
| read fields of the example monster, 200,000 times (read) | 2.38 | 24.6 | 0.0962 | 1984 | 0.00119 |
| build 20,000 example monsters, each in a new builder (build) | 59.8 | 5.25 | 11.4 | 1125 | 0.0532 |

Every difference is significant at p < 0.05 (Wilcoxon's signed-rank test on the paired ratios, and the 95% interval lies beyond 1 by more than 5%, the spread between separate runs).

Not like for like: in build, flatbuffers-py checks number ranges, which Cinch does not; in build, flatbuffers-rs checks size limit on each write, which Cinch does not, and Cinch checks calls in the right order and size limit on the buffer, which flatbuffers-rs does not; in read, flatbuffers-rs checks vector indexes and offsets and vtable lengths and vector and string lengths and alignment and UTF-8 and string terminators and required fields and union type and value together and depth limit and table limit and size limit, which Cinch does not.

What each checks of its input:

- `read`, cinch-flatbuffers: start of each load inside the buffer, end of each load inside the buffer (read in the source, flatbuffers/read.cinch and flatbuffers/build.cinch (load-u8, load-u16, load-u32) at 71aead8)
- `read`, flatbuffers-rs: start of each load inside the buffer, end of each load inside the buffer, vector indexes, offsets, vtable lengths, vector and string lengths, alignment, UTF-8, string terminators, required fields, union type and value together, depth limit, table limit, size limit (read in the source, flatbuffers 26.12.11, src/verifier.rs, src/get_root.rs, src/vector.rs)
- `read`, flatbuffers-py: start of each load inside the buffer, end of each load inside the buffer (read in the source, flatbuffers 23.5.26, python/flatbuffers/table.py, encode.py; Python's documentation of struct.unpack_from)
- `read-verified`, cinch-flatbuffers: start of each load inside the buffer, end of each load inside the buffer, vector indexes, offsets, vtable lengths, vector and string lengths, alignment, UTF-8, string terminators, required fields, union type and value together, depth limit, table limit, size limit (read in the source, flatbuffers/verify.cinch and flatbuffers/read.cinch at 71aead8, index check in bench/monster-pass.cinch)
- `read-verified`, flatbuffers-rs: start of each load inside the buffer, end of each load inside the buffer, vector indexes, offsets, vtable lengths, vector and string lengths, alignment, UTF-8, string terminators, required fields, union type and value together, depth limit, table limit, size limit (read in the source, flatbuffers 26.12.11, src/verifier.rs, src/get_root.rs, src/vector.rs)
- `read-unverified`, cinch-flatbuffers: start of each load inside the buffer, end of each load inside the buffer, vector indexes (read in the source, flatbuffers/read.cinch and flatbuffers/build.cinch (load-u8, load-u16, load-u32) at 71aead8, index check in bench/monster-pass.cinch)
- `read-unverified`, flatbuffers-rs: start of each load inside the buffer, vector indexes (read in the source, flatbuffers 26.12.11, src/endian_scalar.rs, src/primitives.rs, src/vector.rs)
- `read-unverified`, flatbuffers-py: start of each load inside the buffer, end of each load inside the buffer (read in the source, flatbuffers 23.5.26, python/flatbuffers/table.py, encode.py; Python's documentation of struct.unpack_from)
- `build`, cinch-flatbuffers: start and end of each store inside the buffer, calls in the right order, size limit on the buffer (read in the source, flatbuffers/build.cinch at 71aead8)
- `build`, flatbuffers-rs: start and end of each store inside the buffer, size limit on each write (read in the source, flatbuffers 26.12.11, src/builder.rs, built without debug assertions)
- `build`, flatbuffers-py: start and end of each store inside the buffer, calls in the right order, size limit on the buffer, number ranges (read in the source, flatbuffers 23.5.26, python/flatbuffers/builder.py, encode.py; Python's documentation of struct.pack_into)
<!-- portbench:end patched -->

The record above was reviewed for its integrity on 2026-12-23. It timed the code before
0.1.2, on a compiler with patches of ours. The code here builds on plain Cinch, and by
callgrind executes 7% more instructions to verify, 24% more to read and 21% more to build
than the form that needs patch 0013, on one compiler (dd48b4847); its first timing is at the top
of this section.

**Preliminary**: every figure from here to the end of this section, none of them reviewed.

Earlier: main `e5cec2255` with the Cinch Patch Series' Stage 3 patches 0001 to 0013, a VM of 8 cores, Python
3.14; median of 7 rounds after one warm-up, the libraries interleaved:

| workload | cinch-flatbuffers | Rust | Python |
| --- | --- | --- | --- |
| read | 2.40 ms | 1.84 ms | 1701 ms |
| build | 74.9 ms | 5.63 ms | 1151 ms |

2026-12-22, after the reader's `ref-pos` and the handle builder. As ratios to
cinch-flatbuffers: read, Rust 0.77 and Python 710; build, Rust 0.075 and Python 15.4. The
same day's first run, before them, gave 5.41, 1.78 and 1773 ms for read and 184, 5.41 and
1059 ms for build. All three agree on every answer (57,000,000 for read, 4,328,702 for
build), so the three builders also wrote the same number of bytes and the same bytes summed.
Reconnaissance: one machine, one message shape.

What the time goes on, by callgrind on `bench-build.cinch` (200,000 monsters, the build
workload's loop without the other libraries): 12.8G instructions, of which the reference
count calls `dup` and `drop` are 41% and freeing whole records (`release_graph`) 15%. Each
call takes its arguments owned, so a caller retains the builder before a call and releases
its own reference when the let chain ends, and a builder threaded through a chain of calls
is retained and released once per call. A builder that each call consumes (`data %1`)
would take that away; it compiles on both compilers but Stage 3 frees a cell its caller
still holds (the Cinch Patch Series' `stage3/0015`), and with that fixed the retains are
still there until Stage 3 moves a last use rather than copying it. Against Rust's
unchecked read (`--bench`'s `reference`, and the 2026-12-23T1533 record's shim), what is left
of the read gap is bounds checking: every load is
proved in bounds by a branch. On the patched compiler, Rust's read of untrusted input, its
verifier then the reads, takes about ten times as long as this library's (Rust built with fat LTO in one codegen unit), since the verifier walks the whole
buffer each pass; that figure also carries one route call per pass.

The verifier allocates once per table it enters, not once per field: its walk passes the
bytes looked at, the tables and the depth as words, a check returns the new size or a code
saying which test failed, and an error is built only when one does, so the way to `Ok`
allocates nothing but one frame per table or vector of offsets. Strings are checked as UTF-8
where they lie. By callgrind on `bench-verify.cinch` (200,000 verifications of the example
monster, plain and size-prefixed alternating; `run.py callgrind`, Stage 3 with the series at
`--opt 2`), that is 8,482 instructions a verification, against 162,555 when every step built
its state, its result and its job list afresh, which reference counting and freeing made 75%
of the cost. The same workload through Google's Rust verifier (`run.py callgrind --
verify-rust`, `competitors/src/bin/verify.rs`) is 3,274, and it visits the fields the example
leaves out too. Of ours, about a third is still reference counting (the schema's records as
the walk reads them, and the frames), and 7% is the walk's bound, which reads the whole
schema each time. Instruction counts on one machine and one buffer: directional.

## Working here

- **Cinch never runs on the workstation.** `port.json` names the files that go to the machine
  set aside for Cinch and the steps run there, each a script of this repository's in `steps/`,
  run in the shipped tree inside a sandbox (build: no network; fetch: no private network, and
  it runs nothing it downloads). A porting driver, `run.py`, ships the tree and runs a step
  through the runner its user configures; each script reads the places it needs (`$CINCH`,
  `$CINCH_PROJECT`, `$PORT_CACHE`, ...) from its environment, so it also runs by hand on such a
  machine with those set.

  ```
  run.py --list                    # the steps
  run.py test                      # the test suite on the seed compiler
  run.py test -- --opt-level 2     # the same, optimised
  run.py cinch -- check main.cinch # any cinch command, in the shipped tree
  run.py stage3                    # the suite built by Stage 3, at --opt 2
  run.py stage3 -- 0               # the same, unoptimised
  run.py conformance               # Google's Rust runtime as the judge ("Conformance")
run.py callgrind                 # where bench-verify's instructions go; `-- verify-rust`, Rust's
  ```

- **The code compiles on both compilers**, the Rust seed (`test`) and Stage 3
  (`stage3`). A form one of them refuses waits until a patch to each compiler admits it
  (the Cinch Patch Series' `README.md`, "Rules for a compiler patch"). Stage 3 needs
  none of the series' patches from upstream dd48b4847 on. The `test` step's seed carries the
  series' `compiler/` patches, as the runner builds it; the unpatched seed is not tested.
- **A port is measured against the libraries it competes with, Python's and Rust's, on Stage 3,
  and each side calls the others directly** (Pehr, 2026-12-22). Stage 3 is the compiler
  users install; the Python and Rust libraries are what a user would otherwise choose. One
  C-ABI function per workload is implemented three times: in Cinch (`foreign export ccall`),
  in the Rust library (an `extern "C"` function in a competitor crate) and in the Python
  library (the same crate, embedding CPython through pyo3). A Cinch bench calls the Rust
  and Python ones through `foreign import ccall`; a Rust bench and a Python bench (`ctypes`)
  call the Cinch one, linked as a library with the caller supplying `main`. Each times all
  three in one process on one clock and requires the same answer, so the comparison is
  also a differential test. Stage 3 emits a `foreign export` as a plain C symbol, and a
  module linked into C, or into a shared library Python loads, runs (2026-12-22, a
  one-function probe); building a whole program as a library is the driver's next mode.
- **A proof must not cost speed.** Every load in the shipped reader is proved in bounds
  already: Cinch's byte loads refuse to compile without bound evidence, and the branch that
  guards each load supplies it (a byte at a time, or a `u32` under one `I64` bound,
  `0 <= i && i <= wrapping-sub-i64 n 4`). What a stronger statement would add is exact
  positions that cannot wrap. `bench-i64.cinch` runs a table-reading workload on the
  shipped reader; `bench-nat.cinch` runs it on `bench/nat-read`, whose positions are exact
  `Nat` and whose loads take their bounds as evidence. Both exit 0 only when 2M passes sum
  as they should. The shipped reader moves to `Nat` positions when the two run within
  noise of each other; a compiler patch is measured on both (the Cinch Patch Series'
  `README.md`, "Rules for a compiler patch").

  ```
  run.py fetch          # the crates and upstream's source, once, for offline builds
  run.py bench          # both and the Rust reference, 5 rounds, medians, on the seed (a timing step)
  run.py bench-stage3   # the same, built by Stage 3
  ```

  The reference is the same workload written with the Rust `flatbuffers` crate (26.12.11,
  Apache-2.0), `competitors/`' program: it builds the example monster with the crate's builder
  and reads the same fields, 2M passes. 2026-12-21, Stage 3 patched (the Cinch Patch Series' `stage3/`, main
  `afc1a8f94`), `--opt 2`: `I64` 0.05 s, `Nat` 0.27 s, the reference 0.03 s. Again on main
  `e5cec2255`, 2026-12-22: `I64` 0.05 s, `Nat` 0.28 s, the reference 0.03 s, and the suite
  51/51 at `--opt 0` and `--opt 2`. Stage 3
  compiles a module at a time; cinch-project links the modules with ThinLTO, without which
  the `I64` reader takes 0.17 s (friction items 21 and 22). With the load's bound
  through `Nat` (`from-i64 i <= n - 4`, with `data/nat`'s `from-i64`, the standard library's form) the `I64` reader
  ran 2.21G instructions and 0.06 s; on the `I64` bound, 1.68G (friction 23). Of those, about
  45% allocated and freed the `Option` each `get-ref` returns; `ref-pos` reads the same
  field without one, at 0.83G.

  The figures that count are Stage 3's; the seed's speed is not pursued. Stage 3,
  2026-12-22, after `ref-pos` (no `Option` per field): `I64` 0.02 s, `Nat` 0.25 s, the
  reference 0.01 s. The seed, 2026-12-22, `--bench --patched`: `I64` 0.48 s, `Nat` 0.64 s.
  The seed, 2026-12-20, `--opt-level 2`: pinned compiler, `I64` 0.63 s, `Nat` 0.88 s. The pinned
  compiler links the standard library as a prebuilt object the optimiser cannot see into,
  which costs both readers most of their time; 0006 lowers it with the program at
  `--opt-level 2`, as the pinned compiler does under `CINCH_BASE_ARTIFACT=0`. The gap that
  remains is exact `Nat`'s tagged representation: each value is tagged, tag-tested and
  untagged around every operation, and neither `#[inline(always)]` on the small readers
  nor `--case-of-case` removes it (seed friction item 29, in the Cinch Patch Series' friction-rust-seed.md). A bound is written as an
  `if`, not `case decide`, which costs the `Nat` reader a quarter of its time on the pinned
  compiler (item 35); the series' patch 0007 makes the two cost the same.
- **Port, don't invent.** Each test keeps its Rust name in its outcome, so a failure here
  names the Rust test to read. Byte expectations are copied from the Rust source; when one
  fails, check the transcription against the Rust comments first (they split a 4-byte
  offset into "offset" and "padding" pairs).
- **Friction goes to the Cinch Patch Series' log.** Anything about Cinch itself that slowed
  this work (a rule learnt by compiling, a doc that misled) is recorded in cinch-patch-series'
  friction.md, which collects feedback for Cinch's onboarding in one place.
- **Licence.** Apache-2.0 ([LICENSE](LICENSE)), the licence of the FlatBuffers code it
  ports. Our own code is copyright 2026 Pehr Anderson. The gold files and the ported test expectations are Google's, unchanged
  ([gold/README.md](gold/README.md)); the Cinch library is a port and says so.
- **Where it lives.** The public copy is `https://github.com/pehr-net/cinch-flatbuffers`.

## Layout

| Path | What |
| --- | --- |
| `package.toml`, `CHANGES.md` | The library as a Cinch package (name, version, licence, its four modules), and what each release brought |
| `flatbuffers/` | The library: `build` (the builder), `read` (the reader), `verify` (the verifier), `schema` (a schema read from a `.bfbs` file), `error` (what can go wrong) |
| `cinch-flatbuffers.cinch` | `verify` for Rust and Python callers, through cinch-bindings' routes; not built yet |
| `conformance/routes/` | The buffers and schemas those routes are tried on, and the answer each must give |
| `tests/` | The ported suite, one module per Rust test group, and `check` (outcomes, comparisons) |
| `main.cinch` | Runs every test module. At the root, because the module root is the entry file's directory |
| `conformance.cinch`, `conformance/` | The program Google's runtime judges, the judge, and the newest result ("Conformance") |
| `gold/` | Buffers the C++ and Python builders wrote, and their schema |
| `competitors/` | The Rust `flatbuffers` crate's side of the benches: the functions the `crates` route calls, the reader bench's `reference` program and the verifier's `verify`; built on the VM only |
| `bench-verify.cinch` | The verifier alone, 200,000 verifications, for `run.py callgrind` |
| `compare.cinch`, `bench/compare.py`, `bench/routes.cinch` | Every library timed in one Stage 3 process, the medians ("Speed"), and the route calls that reach Rust and Python |
| `routes/crates/` | The routes' bridge configuration (cinch-bindings' project/README.md, "Calling Rust and Python"), locked |
| `bench/` | The reader workload (`monster-pass`), the `Nat`-position reader, `compare.py`, and `medians.py` (the reader benches' medians) |
| `port.json`, `steps/` | What ships to the machine set aside for Cinch, and the steps run there |
| `scratch/` | A run's leavings, ignored by git |

## Feature coverage

<!-- coverage:begin -->
Counted by function, against the Rust crate flatbuffers 26.12.11, by what it exports, and the Python package flatbuffers 26.12.11 where it has more, its FlexBuffers grouped by class: 164 public functions, of which 113 are planned here.

| | of all functions | of the planned ones |
|---|---|---|
| Code | 35% (58 of 164) | 51% (58 of 113) |
| Tests | 21% (36 of 164) | 31% (36 of 113) |
| Proved in bounds | 0% (0 of 164) | 0% (0 of 113) |
| Proved never to trap | 0% (0 of 164) | 0% (0 of 113) |
| Proved to end | 33% (55 of 164) | 48% (55 of 113) |
| Proved right | 0% (0 of 164) | 0% (0 of 113) |

Code: we have it, for a program in Cinch; what Rust and Python can call is said elsewhere on this page. Tests: its answers were compared with the reference or an official test set. The three proofs of safety are counted apart: in bounds (every read and write by index stays inside its buffer), never to trap, and always to end. All three hold of 0% (0 of 164), which is the one figure the results page gives. Proved right: that it gives the right answer is proved. A function with no read by index, or nothing that can trap, is ticked only where a claim covers it, and a type or a constant has nothing to prove and is not. Computed from the committed list and results, never typed in.

**Not written yet:** `FlatBufferBuilder::with_internal_capacity`, `FlatBufferBuilder::from_vec`, `FlatBufferBuilder::from_vec_with_internal_capacity`, `FlatBufferBuilder::collapse`, `FlatBufferBuilder::create_vector_from_iter`, `FlatBufferBuilder::mut_finished_buffer`, `FlatBufferBuilder: Clone and equality`, `Follow: &[u8]`, `Follow: SkipRootOffset`, `Follow: FileIdentifier`, `Follow: SkipFileIdentifier`, `FLATBUFFERS_MAX_BUFFER_SIZE`, `FILE_IDENTIFIER_LENGTH`, `VTABLE_METADATA_FIELDS`, `Table::vtable, and the fields and sizes it gives`, `Table: equality`, `Vector::is_empty`, `Vector::bytes`, `Vector::lookup_by_key`, `Vector::lookup_index_by_key`, `Vector::iter and into_iter`, `Vector: Serialize`, `VectorIter::from_vector`, `VectorIter::from_slice`, `VectorIter: next and nth`, `VectorIter: next_back and nth_back`, `VectorIter: len and size_hint`, `Array: new and len`, `Array::get`, `Array::iter and into_iter`, `Array: into a Rust array`, `Array: Serialize`, `emplace_scalar_array`, `InvalidFlatbuffer: source`, `ErrorTrace and ErrorTraceDetail, with their text`, `Python Builder: Pad and Prep`, `Python Builder: Place, PlaceVOffsetT, PlaceSOffsetT and PlaceUOffsetT`, `Python Builder: PrependSOffsetTRelative`, `Python Builder: PrependVOffsetT`, `Python Builder: CreateString in another encoding`, `Python Table: Union`, `Python Table: GetVOffsetTSlot`, `Python util: GetSizePrefix`, `Python util: GetBufferIdentifier`, `Python util: RemoveSizePrefix`, `Python flexbuffers: GetRoot`, `Python flexbuffers: Loads`, `Python flexbuffers: Dumps`, `Python flexbuffers: Builder`, `Python flexbuffers: Ref`, `Python flexbuffers: the classes of its values`, `Python flexbuffers: Type and BitWidth`.

**Partly written, and counted as not written:**

- `InvalidFlatbuffer: Display`: its own words, and no trace of where in the tree the fault lies
- `Python Builder: Head and Offset`: the offset from the end alone, and not where the bytes start
- `Python reflection: a schema read from a .bfbs file`: what verifying needs, and no names of enums, services, attributes or defaults

**Left out on purpose:**

- `FlatBufferBuilder::new_with_capacity`: deprecated there, for with_capacity
- `FlatBufferBuilder::new_in`, `FlatBufferBuilder::new_in_with_internal_capacity`, `FlatBufferBuilder::collapse_in`, `Allocator and DefaultAllocator`, `FlatBufferBuilder::try_push`, `FlatBufferBuilder::try_push_slot`, `FlatBufferBuilder::try_push_slot_always`, `FlatBufferBuilder::try_end_table`, `FlatBufferBuilder::try_start_vector`, `FlatBufferBuilder::try_end_vector`, `FlatBufferBuilder::try_create_shared_string`, `FlatBufferBuilder::try_create_string`, `FlatBufferBuilder::try_create_byte_string`, `FlatBufferBuilder::try_create_vector`, `FlatBufferBuilder::try_create_vector_from_iter`, `FlatBufferBuilder::try_finish_size_prefixed`, `FlatBufferBuilder::try_finish`, `FlatBufferBuilder::try_finish_minimal`: returns the error of an allocator the caller wrote; a Cinch program has no allocator of its own to write
- `Push: size, alignment and push`, `PushAlignment: new, value and max_of`, `EndianScalar: to_little_endian and from_little_endian`, `Follow::follow`, `FollowStart: new and self_follow`, `SimpleToVerifyInSlice`: Rust's way for generated code to choose a function by type; the function here names its type
- `WIPOffset: new and value`, `WIPOffset::as_union_value`, `ForwardsUOffset, ForwardsVOffset and BackwardsSOffset: value`: tells kinds of offset apart in Rust's types; an offset here is a number
- `SIZE_U8 to SIZE_SIZEPREFIX`: the widths of Rust's types; a width here is written as its number
- `Table: new, buf and loc`: a table here is its buffer and its position, which the caller holds
- `Vector::new and its default`: a vector here is its buffer and its position, which the caller holds
- `follow_cast_ref`, `Array::as_ptr`: steps around the borrow checker or hands out a raw pointer
- `array_init`: fills an array of Rust's, before the language had a function for it
- `Verifier: new and reset`, `Verifier::is_aligned`, `Verifier::range_in_buffer`, `Verifier::in_buffer`, `Verifier::get_u8`, `Verifier::get_uoffset`, `TableVerifier: deref, verifier and finish`, `InvalidFlatbuffer: new_inconsistent_union and new_missing_required`: a step of the verifier that generated Rust code drives; the verifier here takes the schema as data and makes these checks itself
- `Debug text of every type`: text for Rust's own debugging
- `Python Builder: CreateNumpyVector`, `Python Table: GetVectorAsNumpy and GetArrayAsNumpy`, `Python encode: GetVectorAsNumpy`, `Python number_types: to_numpy_type`, `Python compat: import_numpy`: an array of numpy, which only a Python program has
- `Python Builder: assertNested, assertNotNested and assertStructIsInline`: a check the builder here makes itself, and records as an error
- `Python number_types: valid_number and enforce_number`: checks a value Python has given no type; a Cinch value has one
- `Python number_types: floats to and from their bits`: in Cinch's own library
<!-- coverage:end -->
