use super::*;
use crate::store::GameResult;

fn last(cleared: bool) -> LastGame {
    LastGame {
        result: GameResult {
            stage_name: String::from("3"),
            scores: vec![500, 300],
            cleared,
            autopilot: vec![false, true],
        },
        new_hi_score: true,
    }
}

#[test]
fn test_confirm_routes() {
    assert_eq!(
        key_route(GameOverKey::Back, &last(false), false),
        Route::Title
    );
    assert_eq!(
        key_route(GameOverKey::Confirm, &last(false), true),
        Route::ChooseStage {
            stage_name: Some(String::from("3")),
            multi: true
        }
    );
    assert_eq!(
        key_route(GameOverKey::Confirm, &last(true), false),
        Route::Title
    );
}

#[test]
fn test_title_lines() {
    assert_eq!(title_lines(false), vec!["game", "over"]);
    assert_eq!(title_lines(true), vec!["congratulations"]);
}

#[test]
fn test_subtitle_and_hint() {
    assert_eq!(subtitle(false, "3"), "stage 3");
    assert_eq!(subtitle(true, "3"), "all stages cleared");
    assert_eq!(hint(false), "press R to restart");
    assert_eq!(hint(true), "press R to title");
}

#[test]
fn test_centers_text() {
    assert_eq!(center_x("game", 1.0), 112);
    assert_eq!(center_x("congratulations", 0.5), 98);
}

#[test]
fn test_score_lines() {
    let lines = score_lines(&[500, 30], &[false, true], 20000);
    assert_eq!(
        lines,
        vec![
            ScoreLine {
                text: String::from("Ⅰp-   500"),
                cpu: false
            },
            ScoreLine {
                text: String::from("Ⅱp-    30"),
                cpu: true
            },
            ScoreLine {
                text: String::from("HI- 20000"),
                cpu: false
            },
        ]
    );
    assert_eq!(cpu_x(16, &lines[0].text), 16 + 10 * 8);
}

#[test]
fn test_blink_and_position() {
    assert!(!new_hi_score_visible(false, 0.0));
    assert!(new_hi_score_visible(true, 0.0));
    assert!(new_hi_score_visible(true, 499.0));
    assert!(!new_hi_score_visible(true, 500.0));
    assert!(new_hi_score_visible(true, 1000.0));
    assert_eq!(new_hi_score_y(3), 136 + 36 + 4);
}
