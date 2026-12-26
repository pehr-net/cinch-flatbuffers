# cinch-flatbuffers

Checks that a buffer from outside is a well-formed FlatBuffer of your schema, before you read
it. It is the verifier of a FlatBuffers port written in Cinch, a language whose compiler checks
proofs. You bring the schema in FlatBuffers' own binary form, a `.bfbs` file:

```bash
flatc --binary --schema monster.fbs
```

From Python:

```python
import cinch_flatbuffers

schema = open("monster.bfbs", "rb").read()
cinch_flatbuffers.verify(buffer, schema)   # raises CinchError when the buffer is refused
```

From Rust:

```rust
cinch_flatbuffers::verify(&buffer, &schema)?;   // Err(Error { code }) when it is refused
```

Then read the buffer with any FlatBuffers library, and let nothing write to it meanwhile.

| Code | The buffer was refused because |
| --- | --- |
| 1 | a value lies outside the buffer |
| 2 | a value is not aligned |
| 3 | a vtable lies outside the buffer |
| 4 | a required field is missing |
| 5 | a union has a type and no value, or a value and no type |
| 6 | a string is not UTF-8 |
| 7 | a string has no terminating zero |
| 8 | it has more than 1,000,000 tables |
| 9 | more than 2 GiB would be looked at |
| 10 | tables are nested more than 64 deep |
| 11, 12 | this library is at fault: please report it |
| 13 | the schema is not a usable `.bfbs` file |

Limits: a nested FlatBuffer is checked as plain bytes, a union's variant that is not a table is
not looked at, and a schema with 64-bit offsets is refused. The schema is read again at every
call, and both byte strings are copied.

**Take schemas only from a source you trust.** A hostile one can make a check slow, and one of about
10 KB can make it use about 2 GB of memory, by referring to one long name many times.

**A small buffer can make a check slow even with a schema you trust.** It can refer to one string or
table many times, and each visit is checked again: tens of KB can ask for up to 2 GiB of checking.
That is the default limit of Google's Rust library too, and this package offers no way to lower it.

What is proved of the library, and what is only tested, is in the repository's README and its
`port.json`. This is a pre-release. Apache-2.0; derived from Google's FlatBuffers runtime for
Rust, and not affiliated with Google or the FlatBuffers project.
