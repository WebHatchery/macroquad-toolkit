//! Weighted picks and forked streams on the seeded generator.

use macroquad_toolkit::rng::SeededRng;

#[test]
fn weighted_picks_follow_their_weights() {
    let mut rng = SeededRng::new(11);
    let mut counts = [0usize; 3];
    for _ in 0..20_000 {
        counts[rng.weighted_index(&[1.0, 3.0, 0.0]).unwrap()] += 1;
    }
    assert_eq!(counts[2], 0, "a zero weight is never picked");
    let share = counts[1] as f32 / 20_000.0;
    assert!((share - 0.75).abs() < 0.02, "share {share}");
}

#[test]
fn unusable_weights_pick_nothing_or_are_skipped() {
    let mut rng = SeededRng::new(3);
    for weights in [&[][..], &[0.0, 0.0], &[-2.0, f32::NAN]] {
        assert_eq!(rng.weighted_index(weights), None, "{weights:?}");
    }
    for _ in 0..200 {
        let picked = rng.weighted_index(&[f32::INFINITY, -5.0, 2.0, 0.0]);
        assert_eq!(picked, Some(2), "only the finite positive weight can win");
    }
    let names = ["moth", "crow", "toad"];
    let picked = rng.choose_weighted(&names, |name| if *name == "toad" { 1.0 } else { 0.0 });
    assert_eq!(picked, Some(&"toad"));
}

#[test]
fn the_same_seed_picks_the_same_way() {
    let draw = |seed| {
        let mut rng = SeededRng::new(seed);
        (0..32)
            .map(|_| rng.weighted_index(&[2.0, 1.0, 5.0]).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(draw(99), draw(99));
    assert_ne!(draw(99), draw(100));
}

#[test]
fn forked_streams_are_stable_and_independent() {
    let first: Vec<u64> = {
        let mut rng = SeededRng::fork(42, "loot");
        (0..8).map(|_| rng.next_u64()).collect()
    };
    let mut again = SeededRng::fork(42, "loot");
    assert_eq!(first, (0..8).map(|_| again.next_u64()).collect::<Vec<_>>());
    let states = [
        SeededRng::fork(42, "loot").state(),
        SeededRng::fork(42, "weather").state(),
        SeededRng::fork(43, "loot").state(),
        SeededRng::fork(42, "").state(),
    ];
    for (i, a) in states.iter().enumerate() {
        for b in &states[i + 1..] {
            assert_ne!(a, b, "streams collided");
        }
    }
    // Pinned so a change to the hash, which would move every game's forked
    // streams and break their saves and replays, fails here first.
    assert_eq!(SeededRng::fork(1, "loot").state(), PINNED_LOOT_STATE);
}

const PINNED_LOOT_STATE: u64 = 4_845_096_089_573_763_379;
