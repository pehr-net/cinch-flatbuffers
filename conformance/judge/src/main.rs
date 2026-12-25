//! Google's Rust runtime judging cinch-flatbuffers, both ways round.
//!
//! `judge TESTEE TESTS RESULT DATE` runs TESTEE (conformance.cinch, built) once, sends it buffers
//! holding a `Monster`, and writes RESULT (`conformance/result.json`). TESTS is google/flatbuffers'
//! `tests` directory. RESULT names $PORT_COMMIT, where it is set, as the code the cases ran on.
//! The buffers:
//!
//! - `s1-gold`: the monsters upstream keeps, written by its C++, Go and Python runtimes;
//! - `s2-generated`: random monsters written here, every field of the schema among them, half with
//!   their size in front;
//! - `s3-damaged`: buffers of the first two kinds with a few bytes changed, or cut short;
//! - `s4-limits`: one buffer each side of the verifier's limits on depth, tables and size;
//! - `s5-long`: the route case of 125,000 empty tables, conformance/routes/many-small-tables.mon.
//!
//! Before them it reads the schemas of the long route cases (`SCHEMAS`), which conformance.cinch has
//! no use for: Google's runtime must accept each, with `Monster` as its root.
//!
//! A case passes when this library gives Google's verdict (accepted, or refused for the same kind
//! of fault) and, for a buffer both accept, when the monster this library read out of it and
//! wrote anew verifies here, carries the identifier, and equals the monster Google's runtime
//! reads from the first buffer. Exit status 0 when every case passed and the buffers were not
//! one-sided: damaged ones accepted and refused, and every kind of refusal seen.

#[allow(dead_code, unused_imports, mismatched_lifetime_syntaxes, unsafe_op_in_unsafe_fn, clippy::all)]
mod monster_test;

#[allow(dead_code, unused_imports, deprecated, mismatched_lifetime_syntaxes, clippy::all)]
mod reflection_generated;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{ChildStdin, ChildStdout, Command, ExitCode, Stdio};

use fastrand::Rng;
use flatbuffers::{FlatBufferBuilder, InvalidFlatbuffer, WIPOffset};
use monster_test::my_game::example::*;
use monster_test::my_game::{example_2, InParentNamespaceT};

const GENERATED: usize = 2000;
const DAMAGED: usize = 20000;
const SCHEMAS: [&str; 2] = ["many-small-tables.bfbs", "many-fields-one-union.bfbs"];
const KINDS: [&str; 11] = [
    "accepted", "RangeOutOfBounds", "Unaligned", "SignedOffsetOutOfBounds", "MissingRequiredField",
    "InconsistentUnion", "Utf8Error", "MissingNullTerminator", "TooManyTables", "ApparentSizeTooLarge",
    "DepthLimitReached",
];

/// A refusal's number, as conformance.cinch's `kind-code` gives it.
fn kind(e: &InvalidFlatbuffer) -> u8 {
    match e {
        InvalidFlatbuffer::RangeOutOfBounds { .. } => 1,
        InvalidFlatbuffer::Unaligned { .. } => 2,
        InvalidFlatbuffer::SignedOffsetOutOfBounds { .. } => 3,
        InvalidFlatbuffer::MissingRequiredField { .. } => 4,
        InvalidFlatbuffer::InconsistentUnion { .. } => 5,
        InvalidFlatbuffer::Utf8Error { .. } => 6,
        InvalidFlatbuffer::MissingNullTerminator { .. } => 7,
        InvalidFlatbuffer::TooManyTables => 8,
        InvalidFlatbuffer::ApparentSizeTooLarge => 9,
        InvalidFlatbuffer::DepthLimitReached => 10,
    }
}

struct Case {
    name: String,
    prefixed: bool,
    /// Ask for the verdict alone: a monster at a limit is not worth writing anew.
    verdict_only: bool,
    buffer: Vec<u8>,
}

fn root(buffer: &[u8], prefixed: bool) -> Result<Monster<'_>, InvalidFlatbuffer> {
    if prefixed { size_prefixed_root_as_monster(buffer) } else { root_as_monster(buffer) }
}

// Random monsters -----------------------------------------------------------------------

fn maybe<T>(r: &mut Rng, make: impl FnOnce(&mut Rng) -> T) -> Option<T> {
    if r.u8(..) < 100 { Some(make(r)) } else { None }
}

fn many<T>(r: &mut Rng, mut make: impl FnMut(&mut Rng) -> T) -> Option<Vec<T>> {
    maybe(r, |r| (0..r.usize(0..6)).map(|_| make(r)).collect())
}

fn text(r: &mut Rng) -> String {
    (0..r.usize(0..12)).map(|_| if r.bool() { r.char('a'..='z') } else { r.char(..) }).collect()
}

/// A number whose every bit pattern may occur, infinities and NaNs too.
fn f32_of(r: &mut Rng) -> f32 {
    f32::from_bits(r.u32(..))
}

fn f64_of(r: &mut Rng) -> f64 {
    f64::from_bits(r.u64(..))
}

fn color(r: &mut Rng) -> Color {
    Color::from_bits_truncate(r.u8(..))
}

fn test(r: &mut Rng) -> TestT {
    TestT { a: r.i16(..), b: r.i8(..) }
}

fn simple(r: &mut Rng) -> TestSimpleTableWithEnumT {
    let mut t = TestSimpleTableWithEnumT::default();
    t.color = color(r);
    t
}

fn stat(r: &mut Rng) -> StatT {
    let mut s = StatT::default();
    s.id = maybe(r, text);
    s.val = r.i64(..);
    s.count = r.u16(..);
    s
}

fn referrable(r: &mut Rng) -> ReferrableT {
    let mut x = ReferrableT::default();
    x.id = r.u64(..);
    x
}

/// A random monster holding others at most `depth` deep.
fn monster(r: &mut Rng, depth: u32) -> MonsterT {
    let deeper = depth > 0;
    let mut m = MonsterT::default();
    m.name = text(r);
    m.pos = maybe(r, |r| {
        let mut v = Vec3T::default();
        (v.x, v.y, v.z, v.test1) = (f32_of(r), f32_of(r), f32_of(r), f64_of(r));
        (v.test2, v.test3) = (color(r), test(r));
        v
    });
    if r.bool() { m.mana = r.i16(..) }
    if r.bool() { m.hp = r.i16(..) }
    if r.bool() { m.color = color(r) }
    m.inventory = many(r, |r| r.u8(..));
    m.test = match r.u8(0..6) {
        0 if deeper => AnyT::Monster(Box::new(monster(r, depth - 1))),
        1 => AnyT::TestSimpleTableWithEnum(Box::new(simple(r))),
        2 => AnyT::MyGameExample2Monster(Box::new(example_2::MonsterT::default())),
        _ => AnyT::NONE,
    };
    m.test4 = many(r, test);
    m.testarrayofstring = many(r, text);
    if deeper {
        m.testarrayoftables = maybe(r, |r| (0..r.usize(0..3)).map(|_| monster(r, depth - 1)).collect());
        m.enemy = maybe(r, |r| Box::new(monster(r, depth - 1)));
    }
    m.testnestedflatbuffer = many(r, |r| r.u8(..));
    m.testempty = maybe(r, |r| Box::new(stat(r)));
    m.testbool = r.bool();
    if r.bool() {
        (m.testhashs32_fnv1, m.testhashu32_fnv1) = (r.i32(..), r.u32(..));
        (m.testhashs64_fnv1, m.testhashu64_fnv1) = (r.i64(..), r.u64(..));
    }
    if r.bool() {
        (m.testhashs32_fnv1a, m.testhashu32_fnv1a) = (r.i32(..), r.u32(..));
        (m.testhashs64_fnv1a, m.testhashu64_fnv1a) = (r.i64(..), r.u64(..));
    }
    m.testarrayofbools = many(r, |r| r.bool());
    if r.bool() { (m.testf, m.testf2, m.testf3) = (f32_of(r), f32_of(r), f32_of(r)) }
    m.testarrayofstring2 = many(r, text);
    m.testarrayofsortedstruct = many(r, |r| AbilityT { id: r.u32(..), distance: r.u32(..) });
    m.flex = many(r, |r| r.u8(..));
    m.test5 = many(r, test);
    m.vector_of_longs = many(r, |r| r.i64(..));
    m.vector_of_doubles = many(r, f64_of);
    m.parent_namespace_test = maybe(r, |_| Box::new(InParentNamespaceT::default()));
    m.vector_of_referrables = many(r, referrable);
    if r.bool() { m.single_weak_reference = r.u64(..) }
    m.vector_of_weak_references = many(r, |r| r.u64(..));
    m.vector_of_strong_referrables = many(r, referrable);
    if r.bool() { m.co_owning_reference = r.u64(..) }
    m.vector_of_co_owning_references = many(r, |r| r.u64(..));
    if r.bool() { m.non_owning_reference = r.u64(..) }
    m.vector_of_non_owning_references = many(r, |r| r.u64(..));
    m.any_unique = match r.u8(0..6) {
        0 if deeper => AnyUniqueAliasesT::M(Box::new(monster(r, depth - 1))),
        1 => AnyUniqueAliasesT::TS(Box::new(simple(r))),
        2 => AnyUniqueAliasesT::M2(Box::new(example_2::MonsterT::default())),
        _ => AnyUniqueAliasesT::NONE,
    };
    m.any_ambiguous = match r.u8(0..9) {
        0 if deeper => AnyAmbiguousAliasesT::M1(Box::new(monster(r, depth - 1))),
        1 if deeper => AnyAmbiguousAliasesT::M2(Box::new(monster(r, depth - 1))),
        2 if deeper => AnyAmbiguousAliasesT::M3(Box::new(monster(r, depth - 1))),
        _ => AnyAmbiguousAliasesT::NONE,
    };
    m.vector_of_enums = many(r, color);
    if r.bool() { m.signed_enum = Race(r.i8(-1..=2)) }
    m.testrequirednestedflatbuffer = many(r, |r| r.u8(..));
    m.scalar_key_sorted_tables = many(r, stat);
    m.native_inline = maybe(r, test);
    if r.bool() {
        m.long_enum_non_enum_default = LongEnum::from_bits_truncate(r.u64(..));
        m.long_enum_normal_default = LongEnum::from_bits_truncate(r.u64(..));
    }
    if r.bool() {
        (m.nan_default, m.inf_default, m.positive_inf_default) = (f32_of(r), f32_of(r), f32_of(r));
        (m.infinity_default, m.positive_infinity_default) = (f32_of(r), f32_of(r));
        (m.negative_inf_default, m.negative_infinity_default) = (f32_of(r), f32_of(r));
        m.double_inf_default = f64_of(r);
    }
    m
}

fn finished<'a>(mut b: FlatBufferBuilder<'a>, root: WIPOffset<Monster<'a>>, prefixed: bool) -> Vec<u8> {
    if prefixed {
        finish_size_prefixed_monster_buffer(&mut b, root);
    } else {
        finish_monster_buffer(&mut b, root);
    }
    b.finished_data().to_vec()
}

fn packed(m: &MonsterT, prefixed: bool) -> Vec<u8> {
    let mut b = FlatBufferBuilder::new();
    let root = m.pack(&mut b);
    finished(b, root, prefixed)
}

/// `buffer` with one to three changes: a byte or a bit anywhere, a 16-bit or 32-bit word moved a
/// little, set to a small number or to zero, or the end cut off.
fn damaged(r: &mut Rng, buffer: &[u8]) -> Vec<u8> {
    let mut b = buffer.to_vec();
    for _ in 0..r.usize(1..=3) {
        if b.len() < 8 {
            break;
        }
        let at = r.usize(0..b.len());
        let (half, word) = (at & !1, r.usize(0..b.len() / 4) * 4);
        match r.u8(0..8) {
            0 => b[at] = r.u8(..),
            1 => b[at] ^= 1 << r.u8(0..8),
            2 | 3 if half + 2 <= b.len() => {
                let v = u16::from_le_bytes([b[half], b[half + 1]]);
                let v = if r.bool() { 0 } else { v.wrapping_add_signed(r.i16(-8..=8)) };
                b[half..half + 2].copy_from_slice(&v.to_le_bytes());
            }
            4 | 5 => {
                let v = u32::from_le_bytes(b[word..word + 4].try_into().unwrap());
                let v = v.wrapping_add_signed(r.i32(-16..=16));
                b[word..word + 4].copy_from_slice(&v.to_le_bytes());
            }
            6 => b[word..word + 4].copy_from_slice(&r.u32(0..256).to_le_bytes()),
            7 => b.truncate(at),
            _ => {}
        }
    }
    b
}

/// Buffers just inside and just past the verifier's default limits: 64 tables deep, 1,000,000
/// tables, 2 GiB looked at.
fn limits() -> Vec<Case> {
    let case = |name: &str, verdict_only, buffer| Case { name: name.into(), prefixed: false, verdict_only, buffer };
    let nested = |depth: usize| {
        let mut b = FlatBufferBuilder::new();
        let name = b.create_string("m");
        let mut m = Monster::create(&mut b, &MonsterArgs { name: Some(name), ..Default::default() });
        for _ in 1..depth {
            m = Monster::create(&mut b, &MonsterArgs { name: Some(name), enemy: Some(m), ..Default::default() });
        }
        finished(b, m, false)
    };
    // A root whose vector refers to one monster, with `inventory` bytes, `n` times.
    let shared = |n: usize, inventory: usize| {
        let mut b = FlatBufferBuilder::new();
        let name = b.create_string("m");
        let bytes = b.create_vector(&vec![7u8; inventory]);
        let one = Monster::create(&mut b, &MonsterArgs { name: Some(name), inventory: Some(bytes), ..Default::default() });
        let all = b.create_vector(&vec![one; n]);
        let m = Monster::create(&mut b, &MonsterArgs { name: Some(name), testarrayoftables: Some(all), ..Default::default() });
        finished(b, m, false)
    };
    vec![
        case("63 tables deep", false, nested(63)),
        case("64 tables deep", false, nested(64)),
        case("65 tables deep", false, nested(65)),
        case("999,999 tables", true, shared(999_998, 1)),
        case("1,000,000 tables", true, shared(999_999, 1)),
        case("1,000,001 tables", true, shared(1_000_000, 1)),
        case("2,047 MiB looked at", true, shared(2_047, 1 << 20)),
        case("2,049 MiB looked at", true, shared(2_049, 1 << 20)),
    ]
}

// Judging -------------------------------------------------------------------------------

struct Testee {
    input: ChildStdin,
    output: ChildStdout,
}

impl Testee {
    fn ask(&mut self, c: &Case) -> std::io::Result<Vec<u8>> {
        let flags = u8::from(c.prefixed) | u8::from(c.verdict_only) << 1;
        self.input.write_all(&(c.buffer.len() as u32 + 1).to_le_bytes())?;
        self.input.write_all(&[flags])?;
        self.input.write_all(&c.buffer)?;
        self.input.flush()?;
        let mut head = [0; 4];
        self.output.read_exact(&mut head)?;
        let mut answer = vec![0; u32::from_le_bytes(head) as usize];
        self.output.read_exact(&mut answer)?;
        Ok(answer)
    }
}

/// What is wrong with `answer`, if anything; and Google's verdict.
fn judge(c: &Case, answer: &[u8]) -> (u8, Option<String>) {
    let ours = answer.first().copied().unwrap_or(255);
    let theirs = root(&c.buffer, c.prefixed);
    let verdict = theirs.as_ref().map_or_else(kind, |_| 0);
    let fault = match theirs {
        _ if ours != verdict => Some(format!("verdict {ours}, Google's {verdict}")),
        Ok(m) if !c.verdict_only => match root(&answer[1..], c.prefixed) {
            Err(e) => Some(format!("the monster written anew is refused: {e}")),
            Ok(_) if !(if c.prefixed { monster_size_prefixed_buffer_has_identifier } else { monster_buffer_has_identifier })(&answer[1..]) =>
                Some("no identifier".into()),
            // As text, in which a NaN equals itself.
            Ok(ours) => {
                let (a, b) = (format!("{:?}", m.unpack()), format!("{:?}", ours.unpack()));
                let at = a.bytes().zip(b.bytes()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                let near = |s: &str| String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(60)..(at + 40).min(s.len())]).into_owned();
                (a != b).then(|| format!("Google's ...{}... ours ...{}...", near(&a), near(&b)))
            }
        },
        _ => None,
    };
    (verdict, fault)
}

/// Google's verdict on the schema in `name`: how many tables and structs it holds, or what is wrong.
fn long_schema(name: &str) -> Result<String, String> {
    let file = format!("conformance/routes/{name}");
    let bytes = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
    let schema = flatbuffers::root::<reflection_generated::reflection::Schema>(&bytes).map_err(|e| format!("{file}: refused: {e}"))?;
    match schema.root_table() {
        Some(t) if t.name() == "MyGame.Example.Monster" => Ok(format!("{file}: accepted, {} tables and structs", schema.objects().len())),
        _ => Err(format!("{file}: its root is not Monster")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [testee, tests, result, date] = &args[..] else {
        eprintln!("usage: judge TESTEE TESTS RESULT DATE");
        return ExitCode::from(2);
    };
    for name in SCHEMAS {
        match long_schema(name) {
            Ok(said) => println!("{said}"),
            Err(why) => {
                println!("FAIL {why}");
                return ExitCode::from(1);
            }
        }
    }
    let gold = ["monsterdata_test.mon", "monsterdata_python_wire.mon", "monsterdata_go_wire.mon.sp", "unicode_test.mon"];
    let gold: Vec<Case> = gold.iter().map(|f| Case {
        name: f.to_string(),
        prefixed: f.ends_with(".sp"),
        verdict_only: false,
        buffer: std::fs::read(format!("{tests}/{f}")).expect(f),
    }).collect();
    let mut r = Rng::with_seed(20261224);
    let generated: Vec<Case> = (0..GENERATED).map(|i| Case {
        name: format!("generated {i}"),
        prefixed: i % 2 == 1,
        verdict_only: false,
        buffer: packed(&monster(&mut r, 2), i % 2 == 1),
    }).collect();
    let hurt: Vec<Case> = (0..DAMAGED).map(|i| {
        let from = if i % 10 == 0 { r.choice(&gold) } else { r.choice(&generated) }.unwrap();
        Case { name: format!("damaged {i}, from {}", from.name), prefixed: from.prefixed, verdict_only: false, buffer: damaged(&mut r, &from.buffer) }
    }).collect();
    let long = "conformance/routes/many-small-tables.mon";
    let long = vec![Case { name: long.into(), prefixed: false, verdict_only: false, buffer: std::fs::read(long).expect(long) }];
    let sections = [("s1-gold", gold), ("s2-generated", generated), ("s3-damaged", hurt), ("s4-limits", limits()), ("s5-long", long)];

    let mut child = Command::new(testee).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("the testee starts");
    let mut t = Testee { input: child.stdin.take().unwrap(), output: child.stdout.take().unwrap() };
    let (mut lines, mut total, mut failed, mut sound) = (vec![], 0, 0, true);
    let mut seen: BTreeMap<u8, usize> = BTreeMap::new();
    for (section, cases) in &sections {
        let (mut bad, mut accepted) = (0, 0);
        let mut refused: BTreeMap<u8, usize> = BTreeMap::new();
        for c in cases {
            let answer = match t.ask(c) {
                Ok(a) => a,
                Err(e) => {
                    println!("{section}: {}: the testee stopped: {e}", c.name);
                    return ExitCode::from(3);
                }
            };
            let (verdict, fault) = judge(c, &answer);
            *seen.entry(verdict).or_default() += 1;
            *refused.entry(verdict).or_default() += 1;
            accepted += usize::from(verdict == 0);
            if let Some(why) = fault {
                bad += 1;
                if bad <= 5 { println!("FAIL {section}: {}: {why}", c.name) }
            }
        }
        let n = cases.len();
        println!("{section}: {} of {n} pass; Google accepts {accepted} and refuses {}", n - bad, n - accepted);
        // Damage that is always refused, or never, would test half of the verifier.
        sound &= accepted > 0 && (*section != "s3-damaged" || accepted < n) && (*section == "s3-damaged" || *section == "s4-limits" || accepted == n);
        refused.remove(&0);
        let kinds: Vec<String> = refused.iter().map(|(k, m)| format!("    \"{}\": {m}", KINDS[usize::from(*k)])).collect();
        let kinds = if kinds.is_empty() { String::from("{}") } else { format!("{{\n{}\n   }}", kinds.join(",\n")) };
        lines.push(format!("  \"{section}\": {{\n   \"passed\": {},\n   \"total\": {n},\n   \"accepted\": {accepted},\n   \"refused\": {kinds}\n  }}", n - bad));
        (total, failed) = (total + n, failed + bad);
    }
    drop(t);
    let left = child.wait().expect("the testee ends");
    for (k, name) in KINDS.iter().enumerate() {
        println!("{name}: {}", seen.get(&(k as u8)).copied().unwrap_or(0));
    }
    sound &= seen.len() == KINDS.len() && left.success();
    let commit = std::env::var("PORT_COMMIT").ok().filter(|c| !c.is_empty())
        .map_or(String::new(), |c| format!(" \"port_commit\": \"{c}\",\n"));
    std::fs::write(result, format!(
        "{{\n \"suite\": \"Google's Rust runtime, both ways, on google/flatbuffers' Monster\",\n \"passed\": {},\n \"total\": {total},\n \"date\": \"{date}\",\n{commit} \"sections\": {{\n{}\n }}\n}}\n",
        total - failed, lines.join(",\n"))).expect("the result is written");
    if !sound { println!("the cases are one-sided, or the testee did not end well (exit {left})") }
    if failed == 0 && sound { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
