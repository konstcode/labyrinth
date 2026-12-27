//! Levels are drawn as text: `#` wall, `.` floor, `S` start, `F` finish, `O` hole.

use crate::physics::Wall;
use rusty_engine::prelude::Vec2;

pub const TILE_SIZE: f32 = 44.0;

pub const FIRST_LEVEL: &str = "
#########################
#S......#.......#.......#
#.......#.......#.......#
#.......#...O...#...O...#
#...#...#...#...#...#...#
#...#.......#.......#...#
#...#.......#.......#...#
#...#...O...#...O...#...#
#...#########...#####...#
#...........#...........#
#...........#...........#
#...O.......#.......O...#
#...........#########...#
#...........#..........F#
#########################
";

#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    pub walls: Vec<Wall>,
    pub holes: Vec<Vec2>,
    pub start: Vec2,
    pub finish: Vec2,
}

impl Level {
    /// Parse a text map. The map is centered on (0, 0).
    pub fn parse(map: &str) -> Result<Level, String> {
        let rows: Vec<&str> = map
            .lines()
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .collect();
        let height = rows.len();
        let width = rows.first().map_or(0, |row| row.chars().count());

        let (mut walls, mut holes) = (vec![], vec![]);
        let (mut start, mut finish) = (None, None);

        for (y, row) in rows.iter().enumerate() {
            if row.chars().count() != width {
                return Err(format!("row {y} should be {width} tiles long"));
            }
            for (x, tile) in row.chars().enumerate() {
                let on_border = x == 0 || y == 0 || x == width - 1 || y == height - 1;
                if on_border && tile != '#' {
                    return Err(format!("the border is open at column {x}, row {y}"));
                }
                // Text rows go down, but the engine's y axis goes up
                let center = TILE_SIZE
                    * Vec2::new(
                        x as f32 - (width - 1) as f32 / 2.0,
                        (height - 1) as f32 / 2.0 - y as f32,
                    );
                match tile {
                    '#' => walls.push(Wall {
                        center,
                        half_size: Vec2::splat(TILE_SIZE / 2.0),
                    }),
                    '.' => {}
                    'O' => holes.push(center),
                    'S' if start.is_none() => start = Some(center),
                    'F' if finish.is_none() => finish = Some(center),
                    'S' | 'F' => return Err(format!("more than one '{tile}'")),
                    _ => return Err(format!("unknown tile '{tile}'")),
                }
            }
        }
        Ok(Level {
            walls,
            holes,
            start: start.ok_or("no start 'S'")?,
            finish: finish.ok_or("no finish 'F'")?,
        })
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Flood fill: can the finish be reached without crossing walls or holes?
    pub fn is_solvable(map: &str) -> bool {
        let mut grid: Vec<Vec<char>> = map
            .lines()
            .filter(|r| !r.is_empty())
            .map(|r| r.chars().collect())
            .collect();
        let mut todo = vec![];
        for (y, row) in grid.iter().enumerate() {
            for (x, tile) in row.iter().enumerate() {
                if *tile == 'S' {
                    todo.push((x, y));
                }
            }
        }
        while let Some((x, y)) = todo.pop() {
            match grid[y][x] {
                'F' => return true,
                '#' | 'O' => continue,
                _ => grid[y][x] = '#', // visited
            }
            todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        false
    }

    #[test]
    fn first_level_is_valid_and_solvable() {
        Level::parse(FIRST_LEVEL).unwrap();
        assert!(is_solvable(FIRST_LEVEL));
    }

    #[test]
    fn map_is_centered_with_y_up() {
        let level = Level::parse("#####\n#S.F#\n#..O#\n#####").unwrap();
        assert_eq!(level.start, Vec2::new(-1.0, 0.5) * TILE_SIZE);
        assert_eq!(level.finish, Vec2::new(1.0, 0.5) * TILE_SIZE);
        assert_eq!(level.holes, [Vec2::new(1.0, -0.5) * TILE_SIZE]);
        assert_eq!(level.walls.len(), 14);
    }

    #[test]
    fn broken_maps_are_rejected() {
        for map in [
            "",
            "####\n#SF.\n####",    // open border
            "####\n#SF#\n###",     // uneven rows
            "####\n#S.#\n####",    // no finish
            "####\n#.F#\n####",    // no start
            "#####\n#SSF#\n#####", // two starts
            "#####\n#S?F#\n#####", // unknown tile
        ] {
            assert!(Level::parse(map).is_err(), "accepted:\n{map}");
        }
    }
}
