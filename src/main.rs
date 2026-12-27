mod level;
mod maze;
mod physics;

use level::{Level, FIRST_LEVEL, TILE_SIZE};
use log::info;
use physics::{Marble, MAX_TILT};
use rusty_engine::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

const MARBLE_SCALE: f32 = 0.8;
const MARBLE_RADIUS: f32 = 16.5 * MARBLE_SCALE; // 16.5 - radius in ball_blue.collider
const HOLE_RADIUS: f32 = 16.0; // dark pit in hole_end.png, drawn at normal size
const FINISH_SCALE: f32 = 0.75;
const FINISH_RADIUS: f32 = 24.5 * FINISH_SCALE; // 24.5 - radius in hole_start.collider
const WALL_SCALE: f32 = TILE_SIZE / 32.0; // block_small.png is 32x32

const MAZE_COLUMNS: usize = 12;
const MAZE_ROWS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Playing,
    Won,
    Lost,
}

#[derive(Resource)]
struct GameState {
    /// board tilting in some direction
    tilt: Vec2,
    marble: Marble,
    level: Level,
    level_number: u64,
    /// base for random mazes, different in every run
    seed: u64,
    phase: Phase,
}

impl GameState {
    fn new(seed: u64) -> Self {
        let level = Level::parse(FIRST_LEVEL).expect("first level is checked by tests");
        GameState {
            tilt: Vec2::ZERO,
            marble: marble_at(level.start),
            level,
            level_number: 1,
            seed,
            phase: Phase::Playing,
        }
    }

    fn restart(&mut self) {
        self.marble = marble_at(self.level.start);
        self.phase = Phase::Playing;
    }

    /// Every level after the first one is a random maze, with more and more holes
    fn next_level(&mut self) {
        self.level_number += 1;
        let map = maze::generate(
            MAZE_COLUMNS,
            MAZE_ROWS,
            1 + self.level_number as usize,
            self.seed.wrapping_add(self.level_number),
        );
        self.level = Level::parse(&map).expect("generated mazes are always valid");
        self.restart();
    }

    /// Move the marble by one frame and check if it reached a hole or the finish
    fn update(&mut self, delta_time: f32) {
        let (steps, dt) = physics::split_frame(delta_time);
        for _ in 0..steps {
            if self.phase != Phase::Playing {
                return;
            }
            let impact = physics::step(&mut self.marble, self.tilt, &self.level.walls, dt);
            if impact > 50.0 {
                info!("wall hit at {impact:.0} px/s");
            }

            let over = |center, radius| physics::is_over_hole(&self.marble, center, radius);
            if over(self.level.finish, FINISH_RADIUS) {
                self.phase = Phase::Won;
            } else if self.level.holes.iter().any(|h| over(*h, HOLE_RADIUS)) {
                self.phase = Phase::Lost;
            }
        }
    }
}

fn marble_at(position: Vec2) -> Marble {
    Marble {
        position,
        velocity: Vec2::ZERO,
        radius: MARBLE_RADIUS,
    }
}

fn main() {
    // No env_logger here: the engine sets up logging itself (and reads RUST_LOG)
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64);
    let game_state = GameState::new(seed);

    let mut game = Game::new();
    game.window_settings(Window {
        title: "Labyrinth".into(),
        resolution: WindowResolution::new(1280.0, 720.0),
        ..Default::default()
    });
    let marble = game.add_sprite("marble", SpritePreset::RollingBallBlue);
    marble.scale = MARBLE_SCALE;
    marble.layer = 10.0;
    let message = game.add_text("message", "");
    message.translation = Vec2::new(0.0, 345.0);
    message.font_size = 24.0;
    spawn_level(&mut game, &game_state.level);

    game.add_logic(game_logic);
    game.run(game_state);
}

/// Replace the sprites of the previous level (if any) with the new ones
fn spawn_level(engine: &mut Engine, level: &Level) {
    engine.sprites.retain(|label, _| label == "marble");

    // Despite the preset names, the dark HoleEnd looks like a trap and the HoleStart ring like a goal
    for (i, wall) in level.walls.iter().enumerate() {
        let sprite = engine.add_sprite(format!("wall{i}"), SpritePreset::RollingBlockSmall);
        sprite.translation = wall.center;
        sprite.scale = WALL_SCALE;
        sprite.layer = 5.0;
    }
    for (i, hole) in level.holes.iter().enumerate() {
        let sprite = engine.add_sprite(format!("hole{i}"), SpritePreset::RollingHoleEnd);
        sprite.translation = *hole;
    }
    let finish = engine.add_sprite("finish", SpritePreset::RollingHoleStart);
    finish.translation = level.finish;
    finish.scale = FINISH_SCALE;
}

/// Arrow keys or WASD give a full tilt, otherwise the board follows the mouse
fn read_tilt(engine: &Engine) -> Option<Vec2> {
    let axis = |plus: &[KeyCode], minus: &[KeyCode]| {
        engine.keyboard_state.pressed_any(plus) as i8 as f32
            - engine.keyboard_state.pressed_any(minus) as i8 as f32
    };
    let keys = Vec2::new(
        axis(&[KeyCode::Right, KeyCode::D], &[KeyCode::Left, KeyCode::A]),
        axis(&[KeyCode::Up, KeyCode::W], &[KeyCode::Down, KeyCode::S]),
    );
    let input = if keys != Vec2::ZERO {
        keys * MAX_TILT
    } else {
        engine.mouse_state.location()?
    };
    Some(physics::tilt_from_input(input))
}

fn game_logic(engine: &mut Engine, game_state: &mut GameState) {
    let go = engine.keyboard_state.just_pressed(KeyCode::Space)
        || engine.mouse_state.just_pressed(MouseButton::Left);

    if engine.keyboard_state.just_pressed(KeyCode::R) || (go && game_state.phase == Phase::Lost) {
        game_state.restart();
    } else if go && game_state.phase == Phase::Won {
        game_state.next_level();
        spawn_level(engine, &game_state.level);
    }

    // Without keys or a mouse in the window the board is level
    game_state.tilt = read_tilt(engine).unwrap_or(Vec2::ZERO);
    game_state.update(engine.delta_f32);

    if let Some(marble) = engine.sprites.get_mut("marble") {
        marble.translation = game_state.marble.position;
        // Below this speed the direction is just noise
        let velocity = game_state.marble.velocity;
        if velocity.length() > 1.0 {
            marble.rotation = velocity.y.atan2(velocity.x);
        }
        marble.scale = match game_state.phase {
            Phase::Playing => MARBLE_SCALE,
            Phase::Won | Phase::Lost => MARBLE_SCALE * 0.6, // fell into a hole
        };
    }
    if let Some(message) = engine.texts.get_mut("message") {
        message.value = match game_state.phase {
            Phase::Playing => format!("Level {}    R - restart", game_state.level_number),
            Phase::Won => "You won! Click or press Space for the next level".into(),
            Phase::Lost => "Game over! Click or press Space to try again".into(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finish_wins_and_starts_a_new_maze() {
        let mut state = GameState::new(1);
        let first = state.level.clone();
        state.marble.position = state.level.finish;
        state.update(0.016);
        assert_eq!(state.phase, Phase::Won);

        state.next_level();
        assert_eq!((state.phase, state.level_number), (Phase::Playing, 2));
        assert_ne!(state.level, first);
        assert_eq!(state.marble, marble_at(state.level.start));
    }

    #[test]
    fn hole_loses_and_restart_returns_to_start() {
        let mut state = GameState::new(1);
        state.marble.position = state.level.holes[0];
        state.update(0.016);
        assert_eq!(state.phase, Phase::Lost);

        let fallen = state.marble;
        state.tilt = Vec2::new(MAX_TILT, 0.0);
        state.update(0.016);
        assert_eq!(state.marble, fallen, "nothing moves after the game is over");

        state.restart();
        assert_eq!(state.marble, marble_at(state.level.start));
        assert_eq!(state.phase, Phase::Playing);
    }

    #[test]
    fn marble_never_leaves_the_maze() {
        let mut state = GameState::new(3);
        state.next_level();
        state.level.holes.clear();
        for frame in 0..6000 {
            // swing the board around at full tilt, with some very slow frames
            state.tilt = Vec2::from_angle(frame as f32 * 0.037) * MAX_TILT;
            state.update(if frame % 50 == 0 { 0.5 } else { 0.016 });
            state.phase = Phase::Playing;
            for wall in &state.level.walls {
                let contact = physics::contact(state.marble.position, MARBLE_RADIUS, wall);
                assert!(contact.is_none_or(|c| c.depth < 0.5), "inside a wall");
            }
        }
    }
}
