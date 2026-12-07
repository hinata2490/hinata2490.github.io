use utakata_kernel::magic::*;
use utakata_kernel::model::Comp;
fn ord(c: &Comp) -> i32 { let l = actual_law(); let e = Effects::default(); (0..4).map(|k| cost_under(&l, c, &e, k * 90 + 10)).sum::<i32>() / 4 }
fn main() {
    let rows: Vec<(&str, Comp)> = vec![
        ("fire light thing", Comp::new(O_ADD, Q_FIRE, S_THING, D_INSTANT, 1)),
        ("mend thing (matter change)", Comp::new(O_CHANGE, Q_MATTER, S_THING, D_INSTANT, 1)),
        ("mend thing (matter add)", Comp::new(O_ADD, Q_MATTER, S_THING, D_INSTANT, 1)),
        ("find lost (know matter)", Comp::new(O_KNOW, Q_MATTER, S_PLACE, D_INSTANT, 1)),
        ("fever song warmth remove person day 1", Comp::new(O_REMOVE, Q_WARMTH, S_PERSON, D_DAY, 1)),
        ("fever remove person instant 1", Comp::new(O_REMOVE, Q_FEVER, S_PERSON, D_INSTANT, 1)),
        ("brew life add person instant 1", Comp::new(O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 1)),
        ("house fire remove house instant 2", Comp::new(O_REMOVE, Q_FIRE, S_HOUSE, D_INSTANT, 2)),
        ("mortal life add person instant 2", Comp::new(O_ADD, Q_LIFE, S_PERSON, D_INSTANT, 2)),
        ("frost hold warmth place day 2", Comp::new(O_HOLD, Q_WARMTH, S_PLACE, D_DAY, 2)),
        ("rain add water place day 2", Comp::new(O_ADD, Q_WATER, S_PLACE, D_DAY, 2)),
        ("plague remove fever place instant 2", Comp::new(O_REMOVE, Q_FEVER, S_PLACE, D_INSTANT, 2)),
        ("drought add water place season 2", Comp::new(O_ADD, Q_WATER, S_PLACE, D_SEASON, 2)),
        ("burn army add fire place instant 3", Comp::new(O_ADD, Q_FIRE, S_PLACE, D_INSTANT, 3)),
        ("region weather change water region season 2", Comp::new(O_CHANGE, Q_WATER, S_REGION, D_SEASON, 2)),
        ("rain dance move water place season 1", Comp::new(O_MOVE, Q_WATER, S_PLACE, D_SEASON, 1)),
        ("green add growth place season 1", Comp::new(O_ADD, Q_GROWTH, S_PLACE, D_SEASON, 1)),
        ("send fever remove fever place instant 2", Comp::new(O_REMOVE, Q_FEVER, S_PLACE, D_INSTANT, 2)),
        ("call rain add water place season 2", Comp::new(O_ADD, Q_WATER, S_PLACE, D_SEASON, 2)),
        ("break ground remove place instant 3", Comp::new(O_REMOVE, Q_GROUND, S_PLACE, D_INSTANT, 3)),
    ];
    for (n, c) in rows { println!("{:50} {:>10.2}", n, ord(&c) as f64 / 100.0); }
    for lv in 0..6u8 { for s in [20u8,30,40,50,60,100] { print!("{}:{} ", lv, utakata_kernel::mana::efficiency(lv, s)); } println!(); }
}
