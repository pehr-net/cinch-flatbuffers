# Changes

What each release brought, in a few lines; the commits since the last one are in git.

## 0.1.1, 2026-12-24

Builds on Cinch 078988572: every standard-library call is written in the library's qualified
names (`bytes/len-i64`, `string/concat`), and every import selects its names or is
qualified-only, with no whole-module import and no `hiding`. The bytes a program builds and
reads are unchanged. A build needs the Patch Series' Stage 3, as before.

## 0.1.0, 2026-12-23

The first release. A builder, a reader and a verifier driven by a schema given as data,
ported from the Rust runtime (google/flatbuffers v26.12.11) with its tests, and a Cinch
package (`package.toml`) other ports declare under `[[dependencies]]`. cinch-arrow reads and
writes Arrow's IPC metadata through it, verifying every footer and message first. The files
cinch-arrow writes changed once, with this release: its own builder gave every field an
8-byte slot and shared no vtables, and it now writes the layout every reference builder
writes. The data in them is the same, and files written before still read.
