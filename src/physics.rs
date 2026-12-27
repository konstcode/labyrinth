//! Marble physics. Plain functions and structs, so everything can be tested without a window.

use rusty_engine::prelude::Vec2;

/// Tilt is measured in pixels from the center of the window to the mouse.
pub const MAX_TILT: f32 = 300.0;
pub const MIN_TILT: f32 = 50.0;

/// Acceleration (px/s²) per pixel of tilt.
const ACCEL: f32 = 1.5;
/// Share of the speed lost per second (exponential decay). Top speed is MAX_TILT * ACCEL / FRICTION.
const FRICTION: f32 = 1.2;
/// How much speed is kept when bouncing: 0.0 - no bounce, 1.0 - perfect bounce.
const RESTITUTION: f32 = 0.4;
/// Longest simulated step. At top speed the marble moves ~3 px per step, so it can't skip a wall.
const MAX_STEP: f32 = 1.0 / 120.0;
/// After a freeze (e.g. window dragged) don't try to catch up more than this.
const MAX_FRAME: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marble {
    pub position: Vec2,
    pub velocity: Vec2,
    pub radius: f32,
}

/// Axis-aligned rectangle
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub center: Vec2,
    pub half_size: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    /// Unit vector pointing from the wall to the marble
    pub normal: Vec2,
    /// How deep the marble is inside the wall
    pub depth: f32,
}

/// Turn a raw input vector into a board tilt: dead zone in the center, limited length.
pub fn tilt_from_input(input: Vec2) -> Vec2 {
    if input.length() < MIN_TILT {
        Vec2::ZERO
    } else {
        input.clamp_length_max(MAX_TILT)
    }
}

/// Circle vs rectangle: find the closest point of the wall and compare the distance with the radius.
pub fn contact(position: Vec2, radius: f32, wall: &Wall) -> Option<Contact> {
    let offset = position - wall.center;
    let closest = offset.clamp(-wall.half_size, wall.half_size);
    let delta = offset - closest;
    let distance = delta.length();

    if distance >= radius {
        return None;
    }
    if distance > 0.0 {
        return Some(Contact {
            normal: delta / distance,
            depth: radius - distance,
        });
    }
    // The marble center is inside the wall: leave through the nearest side
    let to_side = wall.half_size - offset.abs();
    let (normal, side_depth) = if to_side.x < to_side.y {
        (Vec2::new(offset.x.signum(), 0.0), to_side.x)
    } else {
        (Vec2::new(0.0, offset.y.signum()), to_side.y)
    };
    Some(Contact {
        normal,
        depth: side_depth + radius,
    })
}

/// Push the marble out of the walls and bounce it. Returns the hardest impact speed.
fn resolve_walls(marble: &mut Marble, walls: &[Wall]) -> f32 {
    let mut impact: f32 = 0.0;
    // In a corner the marble touches several walls. Always handling the deepest contact first
    // also keeps the marble from tripping over the seam between two neighbour tiles.
    for _ in 0..4 {
        let deepest = walls
            .iter()
            .filter_map(|wall| contact(marble.position, marble.radius, wall))
            .max_by(|a, b| a.depth.total_cmp(&b.depth));
        let Some(Contact { normal, depth }) = deepest else {
            break;
        };
        marble.position += normal * depth;
        let speed_into_wall = -marble.velocity.dot(normal);
        if speed_into_wall > 0.0 {
            marble.velocity += (1.0 + RESTITUTION) * speed_into_wall * normal;
            impact = impact.max(speed_into_wall);
        }
    }
    impact
}

/// Split a frame into short equal steps. Returns the number of steps and the length of each.
pub fn split_frame(delta_time: f32) -> (u32, f32) {
    let frame = delta_time.clamp(0.0, MAX_FRAME);
    let steps = (frame / MAX_STEP).ceil().max(1.0);
    (steps as u32, frame / steps)
}

/// Advance the marble by one short step. Returns the hardest wall impact speed (0.0 if none).
pub fn step(marble: &mut Marble, tilt: Vec2, walls: &[Wall], dt: f32) -> f32 {
    marble.velocity += tilt * ACCEL * dt;
    marble.velocity *= (-FRICTION * dt).exp();
    marble.position += marble.velocity * dt;
    resolve_walls(marble, walls)
}

/// The marble falls (or finishes) when its center is over the hole.
pub fn is_over_hole(marble: &Marble, hole: Vec2, hole_radius: f32) -> bool {
    marble.position.distance(hole) < hole_radius
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;

    fn marble(x: f32, y: f32) -> Marble {
        Marble {
            position: Vec2::new(x, y),
            velocity: Vec2::ZERO,
            radius: 10.0,
        }
    }

    fn wall(x: f32, y: f32) -> Wall {
        Wall {
            center: Vec2::new(x, y),
            half_size: Vec2::splat(20.0),
        }
    }

    #[test]
    fn tilt_has_dead_zone_and_limit_in_every_direction() {
        assert_eq!(tilt_from_input(Vec2::new(30.0, -30.0)), Vec2::ZERO);
        assert_eq!(
            tilt_from_input(Vec2::new(-100.0, 20.0)),
            Vec2::new(-100.0, 20.0)
        );
        for input in [
            Vec2::X,
            Vec2::NEG_X,
            Vec2::Y,
            Vec2::NEG_Y,
            Vec2::new(-1.0, -1.0),
        ] {
            let tilt = tilt_from_input(input * 5000.0);
            assert!((tilt.length() - MAX_TILT).abs() < 0.01);
            assert!(tilt.normalize().dot(input.normalize()) > 0.999);
        }
    }

    #[test]
    fn marble_speeds_up_gradually_then_coasts_to_a_stop() {
        let mut m = marble(0.0, 0.0);
        let tilt = Vec2::new(200.0, 0.0);
        step(&mut m, tilt, &[], DT);
        let first = m.velocity.x;
        for _ in 0..60 {
            step(&mut m, tilt, &[], DT);
        }
        assert!(first > 0.0 && m.velocity.x > first * 10.0);

        let released_at = m;
        step(&mut m, Vec2::ZERO, &[], DT);
        assert!(m.position.x > released_at.position.x, "keeps rolling");
        assert!(m.velocity.x < released_at.velocity.x, "but slows down");
        for _ in 0..1200 {
            step(&mut m, Vec2::ZERO, &[], DT);
        }
        assert!(m.velocity.length() < 0.1);
    }

    #[test]
    fn contact_on_side_corner_and_inside() {
        let w = wall(0.0, 0.0);
        assert_eq!(contact(Vec2::new(31.0, 0.0), 10.0, &w), None);
        // near the corner, bounding boxes overlap but the circle does not touch
        assert_eq!(contact(Vec2::new(28.0, 28.0), 10.0, &w), None);

        let side = contact(Vec2::new(-25.0, 0.0), 10.0, &w).unwrap();
        assert_eq!((side.normal, side.depth), (Vec2::NEG_X, 5.0));

        let corner = contact(Vec2::new(23.0, 24.0), 10.0, &w).unwrap();
        assert!(corner.normal.distance(Vec2::new(0.6, 0.8)) < 1e-5);
        assert!((corner.depth - 5.0).abs() < 1e-5);

        let inside = contact(Vec2::new(0.0, 15.0), 10.0, &w).unwrap();
        assert_eq!((inside.normal, inside.depth), (Vec2::Y, 15.0));
    }

    #[test]
    fn bounce_reflects_only_the_speed_into_the_wall() {
        let mut m = marble(9.0, 0.0);
        m.velocity = Vec2::new(200.0, 50.0);
        let impact = step(&mut m, Vec2::ZERO, &[wall(40.0, 0.0)], DT);
        assert!(impact > 190.0);
        assert!((m.velocity.x + impact * RESTITUTION).abs() < 0.01);
        assert!(m.velocity.y > 49.0);
        assert!(m.position.x <= 10.0 + 1e-4);
    }

    #[test]
    fn rolls_smoothly_over_seams_between_tiles() {
        let floor: Vec<Wall> = (0..10).map(|i| wall(i as f32 * 40.0, 0.0)).collect();
        let mut m = marble(0.0, 30.0);
        for _ in 0..240 {
            let before = m.velocity.x;
            step(&mut m, Vec2::new(100.0, -250.0), &floor, DT);
            assert!(m.velocity.x > before, "tripped at x = {}", m.position.x);
        }
        assert!(m.position.x > 100.0);
    }

    #[test]
    fn split_frame_is_bounded() {
        for frame in [0.0, 0.001, 0.016, 0.1, 5.0] {
            let (steps, dt) = split_frame(frame);
            assert!(steps >= 1 && dt <= MAX_STEP * 1.001);
            assert!((steps as f32 * dt - frame.min(MAX_FRAME)).abs() < 1e-5);
        }
    }

    #[test]
    fn hole_catches_only_the_center() {
        let m = marble(0.0, 0.0);
        assert!(is_over_hole(&m, Vec2::new(14.0, 0.0), 15.0));
        assert!(!is_over_hole(&m, Vec2::new(16.0, 0.0), 15.0));
    }
}
