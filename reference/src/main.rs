//! The reader bench's workload through Google's Rust runtime: build the example monster
//! twice (plain and size-prefixed), then read it 2M times, alternating, exactly as
//! `bench-i64.cinch` does. Exit 0 only when every pass sums to 285.
//!
//! The reads are the crate's unchecked ones (`root_unchecked`, `Table::get`), what code
//! `flatc` generates runs once a buffer is trusted or verified; verification is not timed.
//! Cinch's reader instead checks every load against the buffer's end, so this is the floor
//! a reader without per-load checks reaches.
use flatbuffers::{
    FlatBufferBuilder, Follow, ForwardsUOffset, Push, PushAlignment, Table, Vector, follow_cast_ref, root_unchecked,
    size_prefixed_root_unchecked,
};
use std::hint::black_box;
use std::process::ExitCode;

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

/// `tests/read.cinch`'s `example-monster`, call for call.
fn example_monster(prefixed: bool) -> Vec<u8> {
    let mut b = FlatBufferBuilder::new();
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
    b.finished_data().to_vec()
}

fn i16_at(s: &[u8], at: usize) -> i64 {
    i16::from_le_bytes([s[at], s[at + 1]]) as i64
}

/// One pass: hp and mana (absent, so its default), a struct field, two vector-of-struct
/// elements and the inventory's five bytes; 285.
#[inline(never)]
fn work(b: &[u8], prefixed: bool) -> i64 {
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

fn main() -> ExitCode {
    let (x, y) = (example_monster(false), example_monster(true));
    let (mut a, mut b, mut prefixed, mut acc) = (&x, &y, false, 0i64);
    for _ in 0..2_000_000 {
        acc += work(black_box(a), black_box(prefixed));
        std::mem::swap(&mut a, &mut b);
        prefixed = !prefixed;
    }
    if acc == 570_000_000 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
