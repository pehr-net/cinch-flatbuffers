//! The verifier bench's workload alone in a process: build the example monster twice (plain and
//! size-prefixed), then verify it 200,000 times through the crate's generated verifier,
//! alternating, as `bench-verify.cinch` does. Exit 0 only when every one verifies. The program
//! callgrind counts beside the Cinch verifier (steps/callgrind.sh, entry `verify-rust`).
use flatbuffers_competitors::{example_monster, verify_passes};
use std::process::ExitCode;

fn main() -> ExitCode {
    let (x, y) = (example_monster(false), example_monster(true));
    if verify_passes(&x, &y, 200_000) == 200_000 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
