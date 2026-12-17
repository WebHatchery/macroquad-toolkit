//! Weighted picks and named child streams on [`SeededRng`].
//!
//! nightmare_shift, stellar_legacy, cultivation, daemon_directorate and
//! dragons_den each roll `total`, subtract weights until the roll goes
//! negative, and differ in what a zero or negative weight does. Ported with
//! the Godot toolkit's `core/det.gd` rules: negative weights count as zero,
//! all-zero weights pick nothing.

use super::SeededRng;

impl SeededRng {
    /// An index into `weights` chosen in proportion to its weight. Negative
    /// and non-finite weights count as zero; `None` when every weight is zero
    /// (or the slice is empty), so the caller decides the fallback instead of
    /// silently getting index 0.
    ///
    /// Draws exactly once whenever it returns `Some`, so adding a candidate
    /// never changes how many numbers later draws see.
    ///
    /// ```
    /// use macroquad_toolkit::rng::SeededRng;
    ///
    /// let mut rng = SeededRng::new(7);
    /// assert_eq!(rng.weighted_index(&[0.0, 3.0, 0.0]), Some(1));
    /// assert_eq!(rng.weighted_index(&[0.0, -1.0]), None);
    /// ```
    pub fn weighted_index(&mut self, weights: &[f32]) -> Option<usize> {
        let usable = |weight: f32| {
            if weight.is_finite() {
                weight.max(0.0)
            } else {
                0.0
            }
        };
        let total: f32 = weights.iter().copied().map(usable).sum();
        if total <= 0.0 {
            return None;
        }
        let mut roll = self.next_f32() * total;
        let mut last = 0;
        for (index, weight) in weights.iter().copied().map(usable).enumerate() {
            if weight <= 0.0 {
                continue;
            }
            last = index;
            roll -= weight;
            if roll < 0.0 {
                return Some(index);
            }
        }
        // Float rounding can leave a sliver of the roll; it belongs to the
        // last candidate that could be picked, never to a zero weight.
        Some(last)
    }

    /// An item of `items` chosen in proportion to `weight(item)`, with the
    /// same rules as [`weighted_index`](Self::weighted_index).
    ///
    /// Order matters: sort candidates by a stable id first when they come out
    /// of a `HashMap`, or the same seed picks differently between runs.
    pub fn choose_weighted<'a, T>(
        &mut self,
        items: &'a [T],
        weight: impl Fn(&T) -> f32,
    ) -> Option<&'a T> {
        let weights: Vec<f32> = items.iter().map(weight).collect();
        self.weighted_index(&weights).map(|index| &items[index])
    }

    /// A generator for one named stream of a seed, so adding draws to one
    /// system (loot, weather, names) does not shift every other system's
    /// sequence. The same seed and name always give the same stream, on every
    /// platform and build: the name is hashed with FNV-1a, not the standard
    /// library's hasher, whose output is allowed to change between releases.
    ///
    /// ```
    /// use macroquad_toolkit::rng::SeededRng;
    ///
    /// let mut loot = SeededRng::fork(42, "loot");
    /// let mut again = SeededRng::fork(42, "loot");
    /// assert_eq!(loot.next_u64(), again.next_u64());
    /// assert_ne!(SeededRng::fork(42, "loot").state(), SeededRng::fork(42, "weather").state());
    /// ```
    pub fn fork(seed: u64, stream: &str) -> SeededRng {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in stream.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        // Mix the seed in through a SplitMix64 finaliser so nearby seeds and
        // nearby names still land far apart.
        let mut mixed = seed ^ hash.rotate_left(29);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        SeededRng::new(mixed ^ (mixed >> 31))
    }
}
