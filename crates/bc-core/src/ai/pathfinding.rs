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
#[path = "../../tests/unit/ai/pathfinding.rs"]
mod tests;
