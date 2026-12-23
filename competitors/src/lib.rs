//! The workloads of cinch-flatbuffers' benches through Google's Rust runtime, the library
//! this repository ports, and the C functions compare.cinch calls to time them beside its own.
//!
//! The example monster is built as `tests/read.cinch`'s `example-monster` builds it, call for
//! call, and read as `bench/monster-pass.cinch`'s `work` reads it. The reads are the crate's
//! unchecked ones (`root_unchecked`, `Table::get`), what code `flatc` generates runs once a
//! buffer is trusted or verified; verification is not timed. Cinch's reader instead checks
//! every load against the buffer's end, so this is the floor a reader without per-load checks
//! reaches.
//!
//! Each workload is one C function with one contract, kept by compare.cinch's own side too:
//!
//! - [`cmp_flatbuffers_rs_read`]: `passes` reads of the plain and the size-prefixed monster,
//!   alternating from the plain one, each pass summing hp, mana (absent, so its default),
//!   `pos.test3.a`, the two `test4` elements' `a` and the five inventory bytes: 285 a pass.
//!   The caller passes the bytes, so every library reads the same ones.
//! - [`cmp_flatbuffers_rs_build`]: `builds` monsters, alternating from the plain one, each in a
//!   new builder, summing their finished lengths; then one more of each kind, adding every byte
//!   of both, so the sum depends on the bytes as well as their count.
//!
//! The crate is built with `panic = "abort"`, so nothing unwinds into the caller.
use std::hint::black_box;

use flatbuffers::{
    FlatBufferBuilder, Follow, ForwardsUOffset, Push, PushAlignment, Table, Vector, follow_cast_ref, root_unchecked,
    size_prefixed_root_unchecked,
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
    unsafe {
        let t: Table = if prefixed { size_prefixed_root_unchecked::<Table>(b) } else { root_unchecked::<Table>(b) };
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

/// The build workload's answer, as the module documentation states it.
pub fn build_passes(builds: i64) -> i64 {
    let mut acc = 0i64;
    let mut prefixed = false;
    for _ in 0..builds {
        let mut b = FlatBufferBuilder::new();
        build_monster(&mut b, prefixed);
        acc = acc.wrapping_add(black_box(b.finished_data()).len() as i64);
        prefixed = !prefixed;
    }
    for prefixed in [false, true] {
        let mut b = FlatBufferBuilder::new();
        build_monster(&mut b, prefixed);
        acc = b.finished_data().iter().fold(acc, |s, &v| s.wrapping_add(v as i64));
    }
    acc
}

/// The `len` bytes at `p`, or an empty slice for a null or negative one.
///
/// # Safety
/// The caller passes `len` readable bytes at `p`, held for the call.
unsafe fn bytes_arg<'a>(p: *const u8, len: i64) -> &'a [u8] {
    if p.is_null() || len <= 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, len as usize) } }
}

/// The read workload over the caller's two buffers, plain (`x`) and size-prefixed (`y`).
/// The buffers are read unchecked, as the module says: the caller passes well-formed ones.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_flatbuffers_rs_read(x: *const u8, x_len: i64, y: *const u8, y_len: i64, passes: i64) -> i64 {
    // SAFETY: the caller holds both buffers for the call.
    let (x, y) = unsafe { (bytes_arg(x, x_len), bytes_arg(y, y_len)) };
    read_passes(x, y, passes)
}

/// The build workload, `builds` monsters.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_flatbuffers_rs_build(builds: i64) -> i64 {
    build_passes(builds)
}
