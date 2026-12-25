# Route cases

`cases.json` holds what `verify` must answer from Rust and Python, and these files are its
arguments. Three are copied unchanged from google/flatbuffers v26.12.11 at 2dd7856f4 (`tests/`),
Apache-2.0: `monster_test.bfbs`, `monsterdata_test.mon` and `monsterdata_python_wire.mon`. Every
`.bin` file is `monsterdata_test.mon` with one change, named by its case, and
`schema-truncated.bfbs` is the start of `monster_test.bfbs`. `many-small-tables.mon`,
`many-small-tables.bfbs` and `many-fields-one-union.bfbs` are written by
`conformance/long_case.py`, the two schemas with `monster_test.bfbs` inside them, and Google's Rust runtime says what their answers are
(`conformance/judge`).
