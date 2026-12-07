use utakata_kernel::events::{EventKind, Reason};
fn main() {
    for seed in [20261207u64, 7, 42] {
        let mut w = utakata_kernel::worldgen::generate(seed);
        let n0 = w.log.events.iter().filter(|e| e.kind == EventKind::TakenIn && e.reason == Reason::Friendship).count();
        w.step(360 * 100);
        let n = w.log.events.iter().filter(|e| e.kind == EventKind::TakenIn && e.reason == Reason::Friendship).count();
        let all = w.log.events.iter().filter(|e| e.kind == EventKind::TakenIn).count();
        println!("seed {seed}: friend {n0} -> {n}, taken in {all}, start {}", w.play_start);
    }
}
