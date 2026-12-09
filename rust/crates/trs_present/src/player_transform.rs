//! Plan 69 (7e1 part 3): `PlayerDrawLayers.DrawPlayer_TransformDrawData` (vanilla `DataStructures/PlayerDrawLayers.cs`
//! 4218-4249) and `DrawPlayer_ScaleDrawData` (4251-4267), as pure functions on the draw data.
//!
//! The draw data here is the part of vanilla's `DrawData` these two functions read and write: the position, the rotation,
//! the scale and the `ignorePlayerRotation` flag. The dust and gore positions of the transform are given as slices of the
//! positions the caller keeps (vanilla moves `Main.dust[i].position` and `Main.gore[i].position`).
//!
//! Vector arithmetic follows XNA's order: `Matrix.CreateRotationZ` gives `M11 = cos, M12 = sin, M21 = -sin, M22 = cos`,
//! and `Vector2.Transform` computes `x * M11 + y * M21 + M41` and `x * M12 + y * M22 + M42` (M41 and M42 are 0).

/// The part of a `DrawData` the player transforms change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawDataItem {
    pub position: [f32; 2],
    pub rotation: f32,
    /// `DrawData.scale` (a Vector2 in vanilla).
    pub scale: [f32; 2],
    pub ignore_player_rotation: bool,
}

/// `Matrix.CreateRotationZ(radians)` as the two-by-two part `Vector2.Transform` reads (M11, M12, M21, M22).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationZ {
    pub m11: f32,
    pub m12: f32,
    pub m21: f32,
    pub m22: f32,
}

impl RotationZ {
    /// XNA: `num = (float)Math.Sin(radians); num2 = (float)Math.Cos(radians);` (the double functions, then float).
    pub fn new(radians: f32) -> Self {
        let num = (radians as f64).sin() as f32;
        let num2 = (radians as f64).cos() as f32;
        RotationZ { m11: num2, m12: num, m21: -num, m22: num2 }
    }

    /// `Vector2.Transform(v, matrix)` for this rotation (the translation row is zero: `+ 0f`).
    pub fn transform(&self, v: [f32; 2]) -> [f32; 2] {
        [v[0] * self.m11 + v[1] * self.m21 + 0f32, v[0] * self.m12 + v[1] * self.m22 + 0f32]
    }
}

/// The player fields `DrawPlayer_TransformDrawData` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformInput {
    /// `drawinfo.Position`, `drawinfo.rotationOrigin`, `drawinfo.rotation`.
    pub position: [f32; 2],
    pub rotation_origin: [f32; 2],
    pub rotation: f32,
    /// `drawinfo.drawPlayer.position` and `Main.screenPosition`.
    pub player_position: [f32; 2],
    pub screen_position: [f32; 2],
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// `PlayerDrawLayers.DrawPlayer_TransformDrawData` (4218-4249): the dust and gore positions and each draw's position turn
/// by the player's rotation about the rotation origin; a draw with `ignorePlayerRotation` keeps its position, and every
/// draw's rotation gets the player's rotation added (the draw keeps its own rotation when it ignores the player's).
/// Vanilla adds the rotation to the draw only when it is not ignored; that is the order here too.
pub fn transform_draw_data(
    t: &TransformInput,
    draws: &mut [DrawDataItem],
    dust: &mut [[f32; 2]],
    gore: &mut [[f32; 2]],
) {
    // Vector2 vector = Position - Main.screenPosition + rotationOrigin; vector2 = player.position + rotationOrigin.
    let vector = add(sub(t.position, t.screen_position), t.rotation_origin);
    let vector2 = add(t.player_position, t.rotation_origin);
    let matrix = RotationZ::new(t.rotation);
    for d in dust.iter_mut() {
        let p = matrix.transform(sub(*d, vector2));
        *d = add(p, vector2);
    }
    for g in gore.iter_mut() {
        let p = matrix.transform(sub(*g, vector2));
        *g = add(p, vector2);
    }
    for value in draws.iter_mut() {
        if !value.ignore_player_rotation {
            let p3 = matrix.transform(sub(value.position, vector));
            value.position = add(p3, vector);
            value.rotation += t.rotation;
        }
    }
}

/// `PlayerDrawLayers.DrawPlayer_ScaleDrawData` (4251-4267): when the scale is not 1, each draw's position moves about the
/// player's feet (`Position + Size * (0.5, 1) - Main.screenPosition`), and its scale is multiplied by the scale.
pub fn scale_draw_data(
    scale: f32,
    position: [f32; 2],
    player_size: [f32; 2],
    screen_position: [f32; 2],
    draws: &mut [DrawDataItem],
) {
    if scale == 1f32 {
        return;
    }
    // Position + drawPlayer.Size * new Vector2(0.5f, 1f) - Main.screenPosition
    let feet = [player_size[0] * 0.5f32, player_size[1] * 1f32];
    let vector = sub(add(position, feet), screen_position);
    for value in draws.iter_mut() {
        let v2 = sub(value.position, vector);
        value.position = [vector[0] + v2[0] * scale, vector[1] + v2[1] * scale];
        value.scale = [value.scale[0] * scale, value.scale[1] * scale];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
    }

    fn item(x: f32, y: f32) -> DrawDataItem {
        DrawDataItem { position: [x, y], rotation: 0.25, scale: [1.0, 1.0], ignore_player_rotation: false }
    }

    #[test]
    fn zero_rotation_is_the_identity_on_positions() {
        let t = TransformInput {
            position: [400.0, 300.0],
            rotation_origin: [10.0, 21.0],
            rotation: 0.0,
            player_position: [6400.0, 4800.0],
            screen_position: [6000.0, 4500.0],
        };
        let mut draws = [item(412.0, 330.0)];
        let mut dust = [[1.0f32, 2.0]];
        let mut gore = [[3.0f32, 4.0]];
        transform_draw_data(&t, &mut draws, &mut dust, &mut gore);
        assert!(close(draws[0].position, [412.0, 330.0]));
        assert!(close(dust[0], [1.0, 2.0]));
        assert!(close(gore[0], [3.0, 4.0]));
        assert_eq!(draws[0].rotation, 0.25);
    }

    #[test]
    fn quarter_turn_moves_a_draw_about_the_origin() {
        // vector = (400 - 0 + 0, 300 - 0 + 0) = (400, 300) with screen (0,0) and origin (0,0); the draw at (401, 300) is one
        // unit right of the origin; a quarter turn (cos ~ 0, sin 1) moves it one unit down: (400, 301).
        let t = TransformInput {
            position: [400.0, 300.0],
            rotation_origin: [0.0, 0.0],
            rotation: std::f32::consts::FRAC_PI_2,
            player_position: [0.0, 0.0],
            screen_position: [0.0, 0.0],
        };
        let mut draws = [item(401.0, 300.0)];
        transform_draw_data(&t, &mut draws, &mut [], &mut []);
        assert!(close(draws[0].position, [400.0, 301.0]), "got {:?}", draws[0].position);
        // The rotation is added: 0.25 + pi/2.
        assert!((draws[0].rotation - (0.25 + std::f32::consts::FRAC_PI_2)).abs() < 1e-6);
    }

    #[test]
    fn ignored_draw_keeps_position_and_rotation() {
        let t = TransformInput {
            position: [400.0, 300.0],
            rotation_origin: [0.0, 0.0],
            rotation: std::f32::consts::FRAC_PI_2,
            player_position: [0.0, 0.0],
            screen_position: [0.0, 0.0],
        };
        let mut draws = [DrawDataItem { ignore_player_rotation: true, ..item(401.0, 300.0) }];
        transform_draw_data(&t, &mut draws, &mut [], &mut []);
        assert_eq!(draws[0].position, [401.0, 300.0]);
        assert_eq!(draws[0].rotation, 0.25);
    }

    #[test]
    fn scale_moves_about_the_feet_and_scales() {
        // feet = position + size * (0.5, 1) - screen = (400 + 10 - 0, 300 + 42 - 0) = (410, 342).
        // A draw at (420, 352) is (10, 10) from the feet; at scale 2 it sits at (430, 362) and its scale doubles.
        let mut draws = [DrawDataItem { scale: [1.5, 0.5], ..item(420.0, 352.0) }];
        scale_draw_data(2.0, [400.0, 300.0], [20.0, 42.0], [0.0, 0.0], &mut draws);
        assert!(close(draws[0].position, [430.0, 362.0]), "got {:?}", draws[0].position);
        assert_eq!(draws[0].scale, [3.0, 1.0]);
    }

    #[test]
    fn scale_of_one_changes_nothing() {
        let mut draws = [DrawDataItem { scale: [1.5, 0.5], ..item(420.0, 352.0) }];
        scale_draw_data(1.0, [400.0, 300.0], [20.0, 42.0], [0.0, 0.0], &mut draws);
        assert_eq!(draws[0].position, [420.0, 352.0]);
        assert_eq!(draws[0].scale, [1.5, 0.5]);
    }
}
