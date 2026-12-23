//! Google's Rust runtime, the library this repository ports, on cinch-flatbuffers' workloads,
//! and the hand-written C-ABI shims the routes are measured against.
//!
//! compare.cinch calls the crate through cinch-bindings' `crates` route (bench/routes.cinch):
//! the plain functions a Rust program would write around it, [`verified_work`],
//! [`example_monster`], [`byte_len`] and [`byte_sum`]. A verified pass checks the buffer whole
//! with the crate's verifier (`root::<Monster>`) and then reads, so it reads any input, as
//! Cinch's reader does by checking every load against the buffer's end. The C functions below
//! run the same workloads behind a C ABI, the read unchecked (`root_unchecked`, `Table::get`, the
//! floor a reader without checks reaches), and Google's Python runtime through CPython embedded
//! in the caller's process.
//!
//! The example monster is built as `tests/read.cinch`'s `example-monster` builds it, call for
//! call, and read as `bench/monster-pass.cinch`'s `work` reads it.
//!
//! Each shim workload is one C function with one contract, kept by compare.cinch's own side too:
//!
//! - [`cmp_flatbuffers_rs_read`]: `passes` reads of the plain and the size-prefixed monster,
//!   alternating from the plain one, each pass summing hp, mana (absent, so its default),
//!   `pos.test3.a`, the two `test4` elements' `a` and the five inventory bytes: 285 a pass.
//!   The caller passes the bytes, so every library reads the same ones.
//! - [`cmp_flatbuffers_rs_build`]: `builds` monsters, alternating from the plain one, each in a
//!   new builder, summing their finished lengths; then one more of each kind, adding every byte
//!   of both, so the sum depends on the bytes as well as their count.
//!
//! [`cmp_flatbuffers_py_read`] and [`cmp_flatbuffers_py_build`] keep the same contracts in
//! Python ([`PYTHON`]); [`cmp_python_start`] starts the interpreter and imports the runtime,
//! so a caller can leave that out of what it times. The crate is built with
//! `panic = "abort"`, so nothing unwinds into the caller.
use std::ffi::CStr;
use std::hint::black_box;
use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyModule};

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

/// What a Python workload returns when the interpreter or the runtime fails.
pub const FAILED: i64 = i64::MIN;

/// The Python side: the workloads as a user of the Python runtime writes them. Monster's
/// accessors and builder helpers are written out as the code `flatc --python` generates for
/// gold/monster_test.fbs (`MonsterStart` opens 62 fields, `CreateVec3` and `CreateTest` lay
/// out the structs, each accessor reads through `Table`), since this repository runs no code
/// generator; the runtime calls are the generated code's own.
pub const PYTHON: &CStr = cr#"
import flatbuffers
from flatbuffers import encode, number_types as N, packer
from flatbuffers.table import Table

def create_test(b, a, x):
    b.Prep(2, 4)
    b.Pad(1)
    b.PrependInt8(x)
    b.PrependInt16(a)
    return b.Offset()

def create_vec3(b):
    b.Prep(8, 32)
    b.Pad(2)
    b.Prep(2, 4)
    b.Pad(1)
    b.PrependInt8(6)
    b.PrependInt16(5)
    b.Pad(1)
    b.PrependUint8(2)
    b.PrependFloat64(3.0)
    b.Pad(4)
    b.PrependFloat32(3.0)
    b.PrependFloat32(2.0)
    b.PrependFloat32(1.0)
    return b.Offset()

def example_monster(prefixed):
    b = flatbuffers.Builder(1024)
    fred = b.CreateString("Fred")
    b.StartObject(62)
    b.PrependUOffsetTRelativeSlot(3, fred, 0)
    nested = b.EndObject()
    b.StartVector(1, 5, 1)
    for v in reversed(range(5)):
        b.PrependUint8(v)
    inv = b.EndVector()
    b.StartVector(4, 2, 2)
    create_test(b, 30, 40)
    create_test(b, 10, 20)
    test4 = b.EndVector()
    name = b.CreateString("MyMonster")
    s1 = b.CreateString("test1")
    s2 = b.CreateString("test2")
    b.StartVector(4, 2, 4)
    b.PrependUOffsetTRelative(s2)
    b.PrependUOffsetTRelative(s1)
    strs = b.EndVector()
    b.StartObject(62)
    b.PrependInt16Slot(2, 80, 100)
    b.PrependUOffsetTRelativeSlot(3, name, 0)
    b.PrependStructSlot(0, create_vec3(b), 0)
    b.PrependUint8Slot(7, 1, 0)
    b.PrependUOffsetTRelativeSlot(8, nested, 0)
    b.PrependUOffsetTRelativeSlot(5, inv, 0)
    b.PrependUOffsetTRelativeSlot(9, test4, 0)
    b.PrependUOffsetTRelativeSlot(10, strs, 0)
    root = b.EndObject()
    if prefixed:
        b.FinishSizePrefixed(root, b"MONS")
    else:
        b.Finish(root, b"MONS")
    return b.Output()

def work(buf, prefixed):
    off = 4 if prefixed else 0
    tab = Table(buf, encode.Get(packer.uoffset, buf, off) + off)
    o = tab.Offset(8)
    hp = tab.Get(N.Int16Flags, o + tab.Pos) if o else 100
    o = tab.Offset(6)
    mana = tab.Get(N.Int16Flags, o + tab.Pos) if o else 150
    o = tab.Offset(4)
    a = tab.Get(N.Int16Flags, o + tab.Pos + 26) if o else 0
    o = tab.Offset(14)
    inv = 0
    if o:
        v = tab.Vector(o)
        for j in range(5):
            inv += tab.Get(N.Uint8Flags, v + j)
    o = tab.Offset(22)
    t = 0
    if o:
        v = tab.Vector(o)
        t = tab.Get(N.Int16Flags, v) + tab.Get(N.Int16Flags, v + 4)
    return hp + mana + a + t + inv

def read(x, y, passes):
    acc = 0
    for i in range(passes):
        acc += work(y, True) if i & 1 else work(x, False)
    return acc

def build(builds):
    acc = 0
    for i in range(builds):
        acc += len(example_monster(i & 1 == 1))
    return acc + sum(example_monster(False)) + sum(example_monster(True))
"#;

static PYTHON_MODULE: OnceLock<Option<Py<PyModule>>> = OnceLock::new();

fn python_module(py: Python<'_>) -> Option<&'static Py<PyModule>> {
    PYTHON_MODULE
        .get_or_init(|| {
            PyModule::from_code(py, PYTHON, c"cinch_flatbuffers_python.py", c"cinch_flatbuffers_python").ok().map(Bound::unbind)
        })
        .as_ref()
}

/// Start CPython and import the Python runtime. 0, or [`FAILED`] when it cannot be imported.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_python_start() -> i64 {
    Python::attach(|py| if python_module(py).is_some() { 0 } else { FAILED })
}

/// Python's answer to `module.function(*args)`, wrapped to 64 bits as the contract's sums are.
fn python_answer(r: PyResult<Bound<'_, PyAny>>) -> Option<i64> {
    r.ok()?.extract::<i128>().ok().map(|v| v as i64)
}

/// The read workload in Python, over copies of the caller's two buffers as `bytes`.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_flatbuffers_py_read(x: *const u8, x_len: i64, y: *const u8, y_len: i64, passes: i64) -> i64 {
    // SAFETY: the caller holds both buffers for the call.
    let (x, y) = unsafe { (bytes_arg(x, x_len), bytes_arg(y, y_len)) };
    Python::attach(|py| {
        let f = python_module(py)?.bind(py).getattr("read").ok()?;
        python_answer(f.call1((PyBytes::new(py, x), PyBytes::new(py, y), passes)))
    })
    .unwrap_or(FAILED)
}

/// The build workload in Python, `builds` monsters.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_flatbuffers_py_build(builds: i64) -> i64 {
    Python::attach(|py| {
        let f = python_module(py)?.bind(py).getattr("build").ok()?;
        python_answer(f.call1((builds,)))
    })
    .unwrap_or(FAILED)
}
