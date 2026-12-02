//! Общие математические хелперы.

#[inline]
pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    // FIX: при a == b в старом коде было 0/0 → NaN. Защита ниже.
    if (b - a).abs() < f32::EPSILON {
        return if x < a { 0.0 } else { 1.0 };
    }
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn bell(x: f32, center: f32, width: f32) -> f32 {
    if width.abs() < f32::EPSILON {
        return if (x - center).abs() < f32::EPSILON {
            1.0
        } else {
            0.0
        };
    }
    (1.0 - ((x - center) / width).powi(2)).clamp(0.0, 1.0)
}
