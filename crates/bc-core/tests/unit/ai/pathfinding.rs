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
