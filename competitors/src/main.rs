//! The reader bench's workload alone in a process: build the example monster twice (plain and
//! size-prefixed), then read it 2M times, alternating, exactly as `bench-i64.cinch` does.
//! Exit 0 only when every pass sums to 285. The workload is the library's (src/lib.rs).
use flatbuffers_competitors::{example_monster, read_passes};
use std::process::ExitCode;

fn main() -> ExitCode {
    let (x, y) = (example_monster(false), example_monster(true));
    if read_passes(&x, &y, 2_000_000) == 570_000_000 { ExitCode::SUCCESS } else { ExitCode::from(1) }
}
