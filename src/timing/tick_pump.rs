//! Frame time into whole simulation ticks, with the hitch guards every
//! fixed-timestep loop in the workspace wrote by hand.
//!
//! biofoundry, dungeon_manager, nanite_swarm, planetfall_engineer,
//! tiny_necromancer and finallanding each carry an `accumulator` field, a
//! `while accumulator >= TICK && ticks < MAX` loop and their own rule for
//! what happens to the time left over when the cap is hit. Ported from the
//! Godot toolkit's `core/tick_pump.gd`.
//!
//! [`IntervalTimer`](super::IntervalTimer) counts intervals for cosmetic
//! timers; `TickPump` is for the simulation step, where a long hitch must not
//! be replayed as hundreds of ticks in one frame.

/// Turns scaled frame time into whole ticks.
///
/// The game scales the time it passes (speed, 0 for pause) and decides what a
/// tick does; the pump only counts. No clock of its own, so the same frame
/// times give the same ticks.
///
/// ```
/// use macroquad_toolkit::timing::TickPump;
///
/// let mut pump = TickPump::new(0.1).with_max_steps(8).with_max_backlog(1.0);
/// let mut steps = 0;
/// // A two-second hitch runs at most eight ticks and keeps one tick of backlog.
/// let ran = pump.run(2.0, || {
///     steps += 1;
///     true
/// });
/// assert_eq!((ran, steps), (8, 8));
/// assert!((pump.carry() - 0.1).abs() < 1e-6);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickPump {
    tick_seconds: f32,
    max_steps: u32,
    max_carry: Option<f32>,
    max_backlog: Option<f32>,
    carry: f32,
}

impl TickPump {
    /// A pump that runs one tick per `tick_seconds` (minimum 1 ms), uncapped.
    pub fn new(tick_seconds: f32) -> Self {
        Self {
            tick_seconds: tick_seconds.max(0.001),
            max_steps: 0,
            max_carry: None,
            max_backlog: None,
            carry: 0.0,
        }
    }

    /// At most `steps` ticks per [`run`](Self::run); 0 is no limit.
    pub fn with_max_steps(mut self, steps: u32) -> Self {
        self.max_steps = steps;
        self
    }

    /// Before stepping, the carry is cut to this many ticks, so a long hitch
    /// is dropped rather than replayed.
    pub fn with_max_carry(mut self, ticks: f32) -> Self {
        self.max_carry = Some(ticks.max(0.0));
        self
    }

    /// After stepping, the time left over is cut to this many ticks: a short
    /// backlog for the next frame. `0.0` drops whatever the step cap left.
    pub fn with_max_backlog(mut self, ticks: f32) -> Self {
        self.max_backlog = Some(ticks.max(0.0));
        self
    }

    /// Adds `seconds` (negative counts as 0) and calls `step` once per whole
    /// tick. `step` returns false to stop early; the tick it just ran still
    /// counts. Returns the ticks run.
    pub fn run(&mut self, seconds: f32, mut step: impl FnMut() -> bool) -> u32 {
        self.carry += seconds.max(0.0);
        if let Some(ticks) = self.max_carry {
            self.carry = self.carry.min(ticks * self.tick_seconds);
        }
        // Same tolerance as IntervalTimer: three 1/30 s frames make a 0.1 s
        // tick even though their f32 sum falls a hair short of it.
        let epsilon = self.tick_seconds * 1e-4;
        let mut done = 0;
        while self.carry + epsilon >= self.tick_seconds
            && (self.max_steps == 0 || done < self.max_steps)
        {
            self.carry = (self.carry - self.tick_seconds).max(0.0);
            done += 1;
            if !step() {
                break;
            }
        }
        if let Some(ticks) = self.max_backlog {
            self.carry = self.carry.min(ticks * self.tick_seconds);
        }
        done
    }

    /// [`run`](Self::run) for loops that step outside the closure: returns
    /// how many ticks are due now and takes them from the carry.
    pub fn take(&mut self, seconds: f32) -> u32 {
        self.run(seconds, || true)
    }

    /// How far the carry is toward the next tick, `0..=1`, to blend views.
    pub fn alpha(&self) -> f32 {
        (self.carry / self.tick_seconds).clamp(0.0, 1.0)
    }

    /// Simulated seconds not yet turned into a tick.
    pub fn carry(&self) -> f32 {
        self.carry
    }

    /// Seconds one tick covers.
    pub fn tick_seconds(&self) -> f32 {
        self.tick_seconds
    }

    /// Changes the tick length, keeping the carry.
    pub fn set_tick_seconds(&mut self, tick_seconds: f32) {
        self.tick_seconds = tick_seconds.max(0.001);
    }

    /// Drops the carry (after a load, a pause screen or a scene change).
    pub fn reset(&mut self) {
        self.carry = 0.0;
    }
}
