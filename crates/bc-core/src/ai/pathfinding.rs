//! Breadth-first path search over the spot grid.

use std::collections::HashSet;

use super::spots::{Spot, DIRS};

/// Finds the shortest spot path to the best matching target.
///
/// The search expands one wave at a time in `dirs` order. A node is expanded
/// only when it is passable. The target predicate may match several reachable
/// spots; `calculate_score` picks the strictly lowest score and ties keep the
/// first one found. Neighbours are queued once per wave, but the predecessor
/// of an already queued spot is overwritten by the later node, exactly like
/// the specification. Returns `[start, ..., end]` or `None`.
pub fn find_path_scored(
    spots: &[Spot],
    start: usize,
    target: &dyn Fn(&Spot) -> bool,
    calculate_score: &dyn Fn(f64, &Spot) -> f64,
) -> Option<Vec<usize>> {
    let mut previous = vec![-1i32; spots.len()];
    let mut distance = vec![f64::INFINITY; spots.len()];

    let mut end: Option<usize> = None;
    let mut min_score = f64::INFINITY;
    let mut step = 0.0;
    let mut frontier = vec![start];

    while !frontier.is_empty() {
        step += 1.0;
        let mut next = Vec::new();
        let mut queued = HashSet::new();
        for u in frontier {
            if !spots[u].can_pass {
                continue;
            }
            distance[u] = step;
            if target(&spots[u]) {
                let score = calculate_score(step, &spots[u]);
                if score < min_score {
                    min_score = score;
                    end = Some(u);
                }
            }
            for dir in DIRS {
                let Some(v) = dir(u) else {
                    continue;
                };
                if distance[v] == f64::INFINITY {
                    if queued.insert(v) {
                        next.push(v);
                    }
                    previous[v] = u as i32;
                }
            }
        }
        frontier = next;
    }

    let end = end?;
    let mut path = Vec::new();
    let mut current = end;
    loop {
        path.push(current);
        if current == start {
            break;
        }
        let parent = previous[current];
        if parent < 0 {
            return None;
        }
        current = parent as usize;
    }
    path.reverse();
    Some(path)
}

/// Finds the shortest path with the default score (the step number).
pub fn find_path(
    spots: &[Spot],
    start: usize,
    target: &dyn Fn(&Spot) -> bool,
) -> Option<Vec<usize>> {
    find_path_scored(spots, start, target, &|step, _spot| step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::spots::N;

    fn grid(blocked: &[usize]) -> Vec<Spot> {
        (0..N * N)
            .map(|t| Spot {
                t,
                can_pass: !blocked.contains(&t),
            })
            .collect()
    }

    #[test]
    fn test_direct_path() {
        let spots = grid(&[]);
        let path = find_path(&spots, 27, &|spot| spot.t == 29);
        assert_eq!(path, Some(vec![27, 28, 29]));
    }

    #[test]
    fn test_impassable_start_is_never_expanded() {
        let spots = grid(&[27]);
        assert_eq!(find_path(&spots, 27, &|spot| spot.t == 27), None);
    }

    #[test]
    fn test_unreachable_returns_none() {
        let spots = grid(&[]);
        assert_eq!(find_path(&spots, 27, &|_| false), None);
    }

    #[test]
    fn test_prefers_lower_score() {
        let spots = grid(&[]);
        let path = find_path_scored(
            &spots,
            27,
            &|spot| spot.t == 29 || spot.t == 53,
            &|_step, spot| (spot.t as f64 - 100.0).abs(),
        );
        assert_eq!(path.map(|path| *path.last().unwrap_or(&0)), Some(53));
    }

    #[test]
    fn test_tie_keeps_first() {
        let spots = grid(&[]);
        let path = find_path_scored(
            &spots,
            27,
            &|spot| spot.t == 29 || spot.t == 53,
            &|_step, _spot| 0.0,
        );
        assert_eq!(path.map(|path| *path.last().unwrap_or(&0)), Some(53));
    }

    #[test]
    fn test_path_starts_at_start_and_avoids_blocked_spots() {
        let spots = grid(&[28]);
        let path = find_path(&spots, 27, &|spot| spot.t == 29).expect("reachable around");
        assert_eq!(path[0], 27);
        assert_eq!(*path.last().unwrap_or(&0), 29);
        assert!(!path.contains(&28));
    }
}
