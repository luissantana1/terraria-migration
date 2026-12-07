//! The blend between two ticks. Entities are drawn at `mix(prev, cur, alpha)`, where `alpha` is the fraction of the
//! current tick that has passed (user decision, 2026-12-06; `VALIDATION_RULES.md`).

/// `GLSL`'s `mix(prev, cur, alpha)`, with `alpha` clamped to 0..1: `prev` at 0, `cur` at 1.
pub fn mix(prev: f32, cur: f32, alpha: f32) -> f32 {
    let a = alpha.clamp(0.0, 1.0);
    prev * (1.0 - a) + cur * a
}

/// [`mix`] on both coordinates of a position.
pub fn position(prev: [f32; 2], cur: [f32; 2], alpha: f32) -> [f32; 2] {
    [mix(prev[0], cur[0], alpha), mix(prev[1], cur[1], alpha)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ends_and_midpoint() {
        assert_eq!(mix(10.0, 30.0, 0.0), 10.0);
        assert_eq!(mix(10.0, 30.0, 1.0), 30.0);
        assert_eq!(mix(10.0, 30.0, 0.5), 20.0);
        assert_eq!(position([0.0, 8.0], [4.0, 0.0], 0.25), [1.0, 6.0]);
    }

    #[test]
    fn alpha_is_clamped() {
        assert_eq!(mix(10.0, 30.0, -1.0), 10.0);
        assert_eq!(mix(10.0, 30.0, 3.0), 30.0);
    }
}
