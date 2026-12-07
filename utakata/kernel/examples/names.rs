use utakata_kernel::names;
fn main() {
    for seed in [1u64, 2] {
        let mut houses = Vec::new();
        let cs = names::build_cultures(seed, &mut houses);
        for (i, c) in cs.iter().enumerate() {
            println!("seed {seed} culture {i}: male {} female {} houses {}", c.male.len(), c.female.len(), c.houses.len());
            println!("  M: {}", c.male.iter().take(70).cloned().collect::<Vec<_>>().join(" "));
            println!("  F: {}", c.female.iter().take(70).cloned().collect::<Vec<_>>().join(" "));
            println!("  H: {}", c.houses.iter().map(|&h| houses[h as usize].clone()).collect::<Vec<_>>().join(" "));
        }
    }
}
