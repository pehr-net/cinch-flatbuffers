//! Google's Rust runtime, the library this repository ports, on cinch-flatbuffers' workloads.
//!
//! compare.cinch calls the crate through cinch-bindings' `crates` route (bench/routes.cinch):
//! the plain functions a Rust program would write around it, [`verified_work`], [`work`],
//! [`example_monster`], [`byte_len`] and [`byte_sum`]. A verified pass checks the buffer whole
//! with the crate's verifier (`root::<Monster>`) and then reads, so it reads any input, as
//! this library's verified read does. [`work`] reads without the verifier (`root_unchecked`,
//! `Table::get`): the crate still checks where each load starts and each vector index, and
//! [`read_passes`] loops over it for the reader bench's `reference` program (src/main.rs).
//!
//! The example monster is built as `tests/read.cinch`'s `example-monster` builds it, call for
//! call, and read as `bench/monster-pass.cinch`'s `work` reads it: hp, mana (absent, so its
//! default), `pos.test3.a`, the two `test4` elements' `a` and the five inventory bytes, 285 a
//! pass.
// The clocks compare.cinch reads around each call: wall, thread CPU, process CPU, the CPU.
pub mod clocks;

use std::hint::black_box;

use flatbuffers::{
    FlatBufferBuilder, Follow, ForwardsUOffset, InvalidFlatbuffer, Push, PushAlignment, SimpleToVerifyInSlice, Table,
    Verifiable, Verifier, Vector, follow_cast_ref, root, root_unchecked, size_prefixed_root, size_prefixed_root_unchecked,
};

/// The schema's `Test` struct: `a: i16`, `b: i8`, one byte of padding, pushed aligned to 2.
/// Byte-aligned, as `flatc` generates a struct; its push alignment is stated below.
#[repr(transparent)]
struct Test([u8; 4]);

/// The schema's `Vec3` struct, 32 bytes pushed aligned to 8; its `test3.a` is the `i16` at 26.
#[repr(transparent)]
struct Vec3([u8; 32]);

impl Push for Test {
    type Output = Test;
    unsafe fn push(&self, dst: &mut [u8], _written_len: usize) {
        dst[..4].copy_from_slice(&self.0);
    }
    fn alignment() -> PushAlignment {
        PushAlignment::new(2)
    }
}

impl Push for Vec3 {
    type Output = Vec3;
    unsafe fn push(&self, dst: &mut [u8], _written_len: usize) {
        dst[..32].copy_from_slice(&self.0);
    }
    fn alignment() -> PushAlignment {
        PushAlignment::new(8)
    }
}

impl<'a> Follow<'a> for Test {
    type Inner = &'a Test;
    unsafe fn follow(buf: &'a [u8], loc: usize) -> &'a Test {
        unsafe { follow_cast_ref::<Test>(buf, loc) }
    }
}

impl<'a> Follow<'a> for Vec3 {
    type Inner = &'a Vec3;
    unsafe fn follow(buf: &'a [u8], loc: usize) -> &'a Vec3 {
        unsafe { follow_cast_ref::<Vec3>(buf, loc) }
    }
}

// Each struct is checked as `flatc --rust` checks one: its bytes in the buffer at its alignment.
impl Verifiable for Test {
    fn run_verifier(v: &mut Verifier, pos: usize) -> Result<(), InvalidFlatbuffer> {
        v.in_buffer::<Self>(pos)
    }
}

impl SimpleToVerifyInSlice for Test {}

impl Verifiable for Vec3 {
    fn run_verifier(v: &mut Verifier, pos: usize) -> Result<(), InvalidFlatbuffer> {
        v.in_buffer::<Self>(pos)
    }
}

/// The schema's `Monster` table, as `flatc --rust` generates its reading side: a `Follow` onto
/// the table, and a `Verifiable` that visits each field the example monster holds with its
/// schema type, the union's `Monster` variant verified as a `Monster` in turn. The generated
/// verifier also visits the 50 fields the example leaves out, each one vtable lookup, and the
/// union's two other variants; this one does not.
pub struct Monster<'a> {
    pub tab: Table<'a>,
}

impl<'a> Follow<'a> for Monster<'a> {
    type Inner = Monster<'a>;
    unsafe fn follow(buf: &'a [u8], loc: usize) -> Monster<'a> {
        Monster { tab: unsafe { Table::new(buf, loc) } }
    }
}

impl Verifiable for Monster<'_> {
    fn run_verifier(v: &mut Verifier, pos: usize) -> Result<(), InvalidFlatbuffer> {
        v.visit_table(pos)?
            .visit_field::<Vec3>("pos", slot(0), false)?
            .visit_field::<i16>("mana", slot(1), false)?
            .visit_field::<i16>("hp", slot(2), false)?
            .visit_field::<ForwardsUOffset<&str>>("name", slot(3), true)?
            .visit_field::<ForwardsUOffset<Vector<'_, u8>>>("inventory", slot(5), false)?
            .visit_field::<u8>("color", slot(6), false)?
            .visit_union::<u8, _>("test_type", slot(7), "test", slot(8), false, |key, v, pos| match key {
                1 => v.verify_union_variant::<ForwardsUOffset<Monster>>("Any::Monster", pos),
                _ => Ok(()),
            })?
            .visit_field::<ForwardsUOffset<Vector<'_, Test>>>("test4", slot(9), false)?
            .visit_field::<ForwardsUOffset<Vector<'_, ForwardsUOffset<&str>>>>("testarrayofstring", slot(10), false)?
            .finish();
        Ok(())
    }
}

fn test(a: i16, b: i8) -> Test {
    let [a0, a1] = a.to_le_bytes();
    Test([a0, a1, b as u8, 0])
}

fn vec3() -> Vec3 {
    let mut s = [0u8; 32];
    s[0..4].copy_from_slice(&1.0f32.to_le_bytes());
    s[4..8].copy_from_slice(&2.0f32.to_le_bytes());
    s[8..12].copy_from_slice(&3.0f32.to_le_bytes());
    s[16..24].copy_from_slice(&3.0f64.to_le_bytes());
    s[24] = 2;
    s[26..28].copy_from_slice(&5i16.to_le_bytes());
    s[28] = 6;
    Vec3(s)
}

/// Field `n`'s vtable entry, as `field-slot` gives it.
const fn slot(n: u16) -> u16 {
    4 + 2 * n
}

/// `tests/read.cinch`'s `example-monster`, call for call, into `b`; its bytes are then
/// `b.finished_data()`.
pub fn build_monster(b: &mut FlatBufferBuilder<'_>, prefixed: bool) {
    let fred = b.create_string("Fred");
    let t1 = b.start_table();
    b.push_slot_always(slot(3), fred);
    let nested = b.end_table(t1);
    let inv = b.create_vector(&[0u8, 1, 2, 3, 4]);
    let test4 = b.create_vector(&[test(10, 20), test(30, 40)]);
    let name = b.create_string("MyMonster");
    let s1 = b.create_string("test1");
    let s2 = b.create_string("test2");
    let strs = b.create_vector(&[s1, s2]);
    let t2 = b.start_table();
    b.push_slot(slot(2), 80i16, 100i16);
    b.push_slot_always(slot(3), name);
    b.push_slot_always(slot(0), &vec3());
    b.push_slot(slot(7), 1u8, 0u8);
    b.push_slot_always(slot(8), nested);
    b.push_slot_always(slot(5), inv);
    b.push_slot_always(slot(9), test4);
    b.push_slot_always(slot(10), strs);
    let root = b.end_table(t2);
    if prefixed {
        b.finish_size_prefixed(root, Some("MONS"));
    } else {
        b.finish(root, Some("MONS"));
    }
}

/// The example monster's bytes, in a builder of its own.
pub fn example_monster(prefixed: bool) -> Vec<u8> {
    let mut b = FlatBufferBuilder::new();
    build_monster(&mut b, prefixed);
    b.finished_data().to_vec()
}

fn i16_at(s: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([s[at], s[at + 1]]) as i64
}

/// One pass: hp and mana (absent, so its default), a struct field, two vector-of-struct
/// elements and the inventory's five bytes; 285.
#[inline(never)]
pub fn work(b: &[u8], prefixed: bool) -> i64 {
    // SAFETY: the caller passes a well-formed monster, as the module says.
    let t: Table = unsafe { if prefixed { size_prefixed_root_unchecked::<Table>(b) } else { root_unchecked::<Table>(b) } };
    read_table(&t)
}

/// The length of `b`, for a route caller holding a built buffer.
pub fn byte_len(b: &[u8]) -> i64 {
    b.len() as i64
}

/// Every byte of `b` added, for a route caller holding a built buffer.
pub fn byte_sum(b: &[u8]) -> i64 {
    b.iter().map(|&x| x as i64).sum()
}

/// One pass through the crate's verifier: the buffer checked whole by `root::<Monster>` (or its
/// size-prefixed form), then read as [`work`] reads it; [`FAILED`] when it does not verify.
#[inline(never)]
pub fn verified_work(b: &[u8], prefixed: bool) -> i64 {
    let m = if prefixed { size_prefixed_root::<Monster>(b) } else { root::<Monster>(b) };
    match m {
        Ok(m) => read_table(&m.tab),
        Err(_) => FAILED,
    }
}

/// The fields a pass reads, from the monster's table `t`, which the caller has verified or
/// trusts.
fn read_table(t: &Table) -> i64 {
    unsafe {
        let hp = t.get::<i16>(slot(2), Some(100)).unwrap_or(0) as i64;
        let mana = t.get::<i16>(slot(1), Some(150)).unwrap_or(0) as i64;
        let a = t.get::<Vec3>(slot(0), None).map_or(0, |v| i16_at(&v.0, 26));
        let inv = t.get::<ForwardsUOffset<Vector<u8>>>(slot(5), None);
        let inv_sum: i64 = inv.map_or(0, |v| (0..5).map(|i| v.get(i) as i64).sum());
        let t4 = t.get::<ForwardsUOffset<Vector<Test>>>(slot(9), None);
        let t = t4.map_or(0, |v| i16_at(&v.get(0).0, 0) + i16_at(&v.get(1).0, 0));
        hp + mana + a + t + inv_sum
    }
}


/// The sum of `passes` passes of [`work`], alternating `x` (plain) and `y` (size-prefixed).
pub fn read_passes(x: &[u8], y: &[u8], passes: i64) -> i64 {
    let (mut a, mut b, mut prefixed, mut acc) = (x, y, false, 0i64);
    for _ in 0..passes {
        acc = acc.wrapping_add(work(black_box(a), black_box(prefixed)));
        std::mem::swap(&mut a, &mut b);
        prefixed = !prefixed;
    }
    acc
}

/// How many of `passes` verifications by the crate's verifier succeed, alternating `x` (plain,
/// `root::<Monster>`) and `y` (size-prefixed), nothing read: `bench-verify.cinch`'s workload.
pub fn verify_passes(x: &[u8], y: &[u8], passes: i64) -> i64 {
    let (mut a, mut b, mut prefixed, mut ok) = (x, y, false, 0i64);
    for _ in 0..passes {
        let m = if prefixed { size_prefixed_root::<Monster>(black_box(a)) } else { root::<Monster>(black_box(a)) };
        ok += i64::from(black_box(m).is_ok());
        std::mem::swap(&mut a, &mut b);
        prefixed = !prefixed;
    }
    ok
}

/// What a verified pass returns when the buffer does not verify.
pub const FAILED: i64 = i64::MIN;
