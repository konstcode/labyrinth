//! Random maze generation.
//!
//! The maze is a graph: cells are nodes, passages are edges. A depth-first walk that never enters
//! a visited cell builds a spanning tree, so there is exactly one path between any two cells.

/// Small random generator (SplitMix64). The same seed always gives the same maze.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

/// Generate a text map (see the `level` module) with `columns` x `rows` cells.
/// Cells are at odd positions and walls between them at even ones, so the map is
/// `2 * columns + 1` tiles wide and `2 * rows + 1` tiles high.
pub fn generate(columns: usize, rows: usize, max_holes: usize, seed: u64) -> String {
    assert!(columns * rows >= 2, "a maze needs a start and a finish");
    let mut rng = Rng(seed);
    let (width, height) = (2 * columns + 1, 2 * rows + 1);
    let mut grid = vec![vec!['#'; width]; height];

    // Depth-first walk from the top left cell. `path` is the way back to the start,
    // so its length is also the distance from the start.
    let start = (1, 1);
    let mut path = vec![start];
    let mut dead_ends = vec![];
    let mut moved_forward = false;
    grid[1][1] = 'S';
    while let Some(&(x, y)) = path.last() {
        let mut next = vec![];
        if x > 1 {
            next.push((x - 2, y));
        }
        if x + 2 < width {
            next.push((x + 2, y));
        }
        if y > 1 {
            next.push((x, y - 2));
        }
        if y + 2 < height {
            next.push((x, y + 2));
        }
        next.retain(|&(nx, ny)| grid[ny][nx] == '#');

        if next.is_empty() {
            // Stuck right after a move forward means this cell is a dead end
            if moved_forward {
                dead_ends.push((path.len(), x, y));
            }
            moved_forward = false;
            path.pop();
        } else {
            let (nx, ny) = next[rng.below(next.len())];
            grid[(y + ny) / 2][(x + nx) / 2] = '.';
            grid[ny][nx] = '.';
            path.push((nx, ny));
            moved_forward = true;
        }
    }

    // The farthest cell is always a dead end: make it the finish
    dead_ends.sort_unstable();
    let (_, x, y) = dead_ends.pop().expect("a tree has at least one leaf");
    grid[y][x] = 'F';

    // Holes go only into the other dead ends, so they never block the way to the finish
    for _ in 0..max_holes.min(dead_ends.len()) {
        let (_, x, y) = dead_ends.swap_remove(rng.below(dead_ends.len()));
        grid[y][x] = 'O';
    }

    let lines: Vec<String> = grid.into_iter().map(String::from_iter).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{tests::is_solvable, Level};

    #[test]
    fn mazes_are_valid_and_solvable() {
        for seed in 0..500 {
            let map = generate(12, 7, 6, seed);
            let level = Level::parse(&map).unwrap();
            assert!(level.holes.len() <= 6);
            assert!(is_solvable(&map), "seed {seed}:\n{map}");
        }
    }

    #[test]
    fn maze_is_a_spanning_tree() {
        // A tree over n cells has n - 1 edges, so n + (n - 1) tiles are open
        let map = generate(12, 7, 6, 42);
        assert_eq!(
            map.chars().filter(|c| !"#\n".contains(*c)).count(),
            2 * 12 * 7 - 1
        );
    }

    #[test]
    fn seed_decides_the_maze() {
        assert_eq!(generate(12, 7, 6, 1), generate(12, 7, 6, 1));
        assert_ne!(generate(12, 7, 6, 1), generate(12, 7, 6, 2));
    }

    #[test]
    fn tiny_mazes_work() {
        for (columns, rows) in [(2, 1), (1, 2), (2, 2)] {
            Level::parse(&generate(columns, rows, 9, 7)).unwrap();
        }
    }
}
