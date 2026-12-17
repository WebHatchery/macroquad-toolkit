//! The fixed-step pump runs whole ticks and guards against hitches.

use macroquad_toolkit::timing::TickPump;

#[test]
fn frame_time_becomes_whole_ticks_with_the_remainder_carried() {
    let mut pump = TickPump::new(0.1);
    // Three 1/30 s frames are one tick despite their f32 sum falling short.
    let ticks: Vec<u32> = (0..6).map(|_| pump.take(1.0 / 30.0)).collect();
    assert_eq!(ticks, vec![0, 0, 1, 0, 0, 1]);
    assert_eq!(pump.take(0.05), 0);
    assert!((pump.alpha() - 0.5).abs() < 1e-3);
    assert_eq!(pump.take(-1.0), 0, "negative time is ignored");
    pump.reset();
    assert_eq!((pump.carry(), pump.alpha()), (0.0, 0.0));
}

#[test]
fn caps_limit_a_hitch_before_and_after_stepping() {
    for (pump, expected_ticks, expected_carry) in [
        (TickPump::new(0.1).with_max_steps(4), 4, 0.6),
        (
            TickPump::new(0.1).with_max_steps(4).with_max_backlog(1.0),
            4,
            0.1,
        ),
        (
            TickPump::new(0.1).with_max_steps(4).with_max_backlog(0.0),
            4,
            0.0,
        ),
        (TickPump::new(0.1).with_max_carry(2.5), 2, 0.05),
    ] {
        let mut pump = pump;
        assert_eq!(pump.take(1.0), expected_ticks, "{pump:?}");
        assert!((pump.carry() - expected_carry).abs() < 1e-4, "{pump:?}");
    }
}

#[test]
fn a_step_can_stop_the_run_early() {
    let mut pump = TickPump::new(0.25);
    let mut seen = 0;
    let ran = pump.run(1.0, || {
        seen += 1;
        seen < 2
    });
    assert_eq!((ran, seen), (2, 2), "the stopping tick still counts");
    assert_eq!(pump.take(0.0), 2, "the unrun ticks wait for the next call");
}
