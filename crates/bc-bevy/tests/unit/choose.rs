use super::*;

fn stages() -> Vec<String> {
    vec![String::from("1"), String::from("2"), String::from("3")]
}

#[test]
fn test_carousel_edges() {
    let mut carousel = Carousel::new(0, 3);
    assert_eq!(carousel.previous(), None);
    assert_eq!(carousel.next(), Some(1));
    assert!(!carousel.move_left());
    assert!(carousel.move_right());
    assert_eq!(carousel.index(), 1);

    let mut last = Carousel::new(2, 3);
    assert_eq!(last.next(), None);
    assert!(!last.move_right());
    assert!(last.move_left());
    assert_eq!(last.index(), 1);
}

#[test]
fn test_carousel_clamps() {
    assert_eq!(Carousel::new(9, 3).index(), 2);
    assert_eq!(Carousel::new(0, 0).index(), 0);
    assert_eq!(Carousel::new(0, 0).next(), None);
}

#[test]
fn test_starts_at_named_stage() {
    let screen = ChooseStage::new(stages(), "2", true);
    assert_eq!(screen.current(), Some("2"));
    assert_eq!(screen.carousel().index(), 1);
    assert!(screen.multi());
    assert_eq!(screen.label(), "stage 2");
}

#[test]
fn test_unknown_stage_falls_back_to_first() {
    let screen = ChooseStage::new(stages(), "9", false);
    assert_eq!(screen.current(), Some("1"));
}

#[test]
fn test_moves_replace_history() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("1")),
        multi: false,
    });
    let mut screen = ChooseStage::new(stages(), "1", false);
    let revision = history.revision();
    assert!(screen.move_right(&mut history));
    assert_eq!(history.revision(), revision + 1);
    assert_eq!(
        history.current(),
        Some(&Route::ChooseStage {
            stage_name: Some(String::from("2")),
            multi: false
        })
    );
    assert!(screen.move_left(&mut history));
    assert_eq!(
        history.current(),
        Some(&Route::ChooseStage {
            stage_name: Some(String::from("1")),
            multi: false
        })
    );
    let revision = history.revision();
    assert!(!screen.move_left(&mut history));
    assert_eq!(history.revision(), revision);
}

#[test]
fn test_play_pushes_battle_route() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("2")),
        multi: true,
    });
    let screen = ChooseStage::new(stages(), "2", true);
    screen.play(&mut history);
    assert_eq!(
        history.current(),
        Some(&Route::Battle {
            stage_name: Some(String::from("2")),
            multi: true
        })
    );
}

#[test]
fn test_back_replaces_with_title() {
    let mut history = RouteHistory::new(Route::ChooseStage {
        stage_name: Some(String::from("2")),
        multi: false,
    });
    let screen = ChooseStage::new(stages(), "2", false);
    screen.back(&mut history);
    assert_eq!(history.current(), Some(&Route::Title));
}
