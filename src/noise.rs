//! Small deterministic value-noise helpers for seeded maps.
//!
//! The interpolation and hashing live here so projects can share the
//! reproducibility guarantee without sharing their terrain vocabulary.

/// A smooth deterministic value field over integer coordinates.
pub fn seeded_value(seed: u64, x: i32, y: i32, scale: f32) -> f32 {
    let scale = scale.max(1.0);
    let fx = x as f32 / scale;
    let fy = y as f32 / scale;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = smooth(fx - x0);
    let ty = smooth(fy - y0);
    let (x0, y0) = (x0 as i64, y0 as i64);
    let top = lerp(corner(seed, x0, y0), corner(seed, x0 + 1, y0), tx);
    let bottom = lerp(corner(seed, x0, y0 + 1), corner(seed, x0 + 1, y0 + 1), tx);
    lerp(top, bottom, ty)
}

/// Seeded gradient noise over continuous coordinates, roughly within `-1.0..=1.0`.
///
/// Unlike [`seeded_value`] it shows no lattice blocks, which suits terrain and
/// other fields that are shaded or contoured.
#[inline]
pub fn seeded_gradient(seed: u32, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (dx, dy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i32, y0 as i32);
    let (jx, jy) = (ix.wrapping_add(1), iy.wrapping_add(1));
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let across = ease(dx);
    let top = lerp(
        slope(seed, ix, iy, dx, dy),
        slope(seed, jx, iy, dx - 1.0, dy),
        across,
    );
    let bottom = lerp(
        slope(seed, ix, jy, dx, dy - 1.0),
        slope(seed, jx, jy, dx - 1.0, dy - 1.0),
        across,
    );
    lerp(top, bottom, ease(dy)) * 1.5
}

/// Sum `octaves` of [`seeded_gradient`], each twice as fine and half as strong.
#[inline]
pub fn seeded_fractal(seed: u32, x: f32, y: f32, octaves: u32) -> f32 {
    let (mut total, mut strength, mut scale, mut limit) = (0.0, 1.0, 1.0, 0.0);
    for octave in 0..octaves {
        let seed = seed.wrapping_add(octave.wrapping_mul(1013));
        total += seeded_gradient(seed, x * scale, y * scale) * strength;
        limit += strength;
        strength *= 0.5;
        scale *= 2.0;
    }
    if limit > 0.0 {
        total / limit
    } else {
        0.0
    }
}

/// A well-mixed deterministic hash of one lattice cell.
#[inline]
pub fn seeded_cell(seed: u32, x: i32, y: i32) -> u32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Contribution of one lattice corner's direction to a nearby point.
#[inline]
fn slope(seed: u32, x: i32, y: i32, dx: f32, dy: f32) -> f32 {
    const DIAGONAL: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const DIRECTIONS: [(f32, f32); 8] = [
        (1.0, 0.0),
        (DIAGONAL, DIAGONAL),
        (0.0, 1.0),
        (-DIAGONAL, DIAGONAL),
        (-1.0, 0.0),
        (-DIAGONAL, -DIAGONAL),
        (0.0, -1.0),
        (DIAGONAL, -DIAGONAL),
    ];
    let (gx, gy) = DIRECTIONS[(seeded_cell(seed, x, y) & 7) as usize];
    gx * dx + gy * dy
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn corner(seed: u64, x: i64, y: i64) -> f32 {
    let mut h = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 33;
    h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    h ^= h >> 33;
    h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    h ^= h >> 33;
    (h >> 40) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::seeded_value;

    #[test]
    fn field_is_deterministic_and_bounded() {
        let a = seeded_value(42, 7, -3, 4.0);
        assert_eq!(a, seeded_value(42, 7, -3, 4.0));
        assert!((0.0..=1.0).contains(&a));
    }
}
