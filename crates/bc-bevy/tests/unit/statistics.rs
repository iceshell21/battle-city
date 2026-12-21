use super::*;

#[test]
fn test_player_title() {
    assert_eq!(player_title("Ⅰ", false), "Ⅰ-PLAYER");
    assert_eq!(player_title("Ⅱ", true), "Ⅱ-CPU");
}

#[test]
fn test_total() {
    assert_eq!(total(&[1, 2, 3, 4]), 10);
    assert_eq!(total(&[-1, 0, 0, 0]), -1);
    assert_eq!(total(&[0, 0, 0, 0]), 0);
}

#[test]
fn test_points_padding() {
    assert_eq!(left_pts(3, 0), " 300");
    assert_eq!(right_pts(3, 0), "300 ");
    assert_eq!(left_pts(1, 1), " 200");
    assert_eq!(left_pts(-1, 0), "    ");
    assert_eq!(right_pts(-1, 0), "    ");
}

#[test]
fn test_count_padding() {
    assert_eq!(left_count(2), " 2");
    assert_eq!(right_count(2), "2 ");
    assert_eq!(left_count(-1), "  ");
    assert_eq!(right_count(-1), "  ");
    assert_eq!(left_count(12), "12");
}

#[test]
fn test_rows() {
    assert_eq!(left_row(1, 1), " 200 PTS  1");
    assert_eq!(right_row(1, 1), "→ 1  PTS 200 ");
    assert_eq!(left_row(-1, 0), "     PTS   ");
    assert_eq!(right_row(-1, 0), "→    PTS     ");
}

#[test]
fn test_total_text() {
    assert_eq!(total_text(5, false, false), "  ");
    assert_eq!(total_text(5, false, true), "  ");
    assert_eq!(total_text(5, true, false), " 5");
    assert_eq!(total_text(5, true, true), "5 ");
    assert_eq!(total_text(12, true, false), "12");
}

#[test]
fn test_score_text() {
    assert_eq!(score_text(42, true), "      42");
    assert_eq!(score_text(42, false), "42");
}
