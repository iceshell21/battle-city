use super::*;

const KEY_A: KeyCode = KeyCode::new(11);
const KEY_B: KeyCode = KeyCode::new(12);
const ESC: KeyCode = KeyCode::new(13);

#[test]
fn test_rows_and_positions() {
    assert_eq!(OptionsRow::ALL.len(), 8);
    assert_eq!(OptionsRow::Action(Action::Up).y(), 72);
    assert_eq!(OptionsRow::Action(Action::Fire).y(), 152);
    assert_eq!(OptionsRow::Autopilot.y(), 172);
    assert_eq!(OptionsRow::Reset.y(), 192);
    assert_eq!(OptionsRow::Back.y(), 208);
}

#[test]
fn test_navigation_wraps() {
    let mut menu = OptionsMenu::default();
    menu.move_up();
    assert_eq!(menu.row(), OptionsRow::Back);
    menu.move_down();
    assert_eq!(menu.row(), OptionsRow::Action(Action::Up));
}

#[test]
fn test_toggles_column_and_autopilot() {
    let mut menu = OptionsMenu::default();
    let mut autopilot = true;
    menu.move_right(&mut autopilot);
    assert_eq!(menu.column(), 1);
    assert!(autopilot);
    menu.move_left(&mut autopilot);
    assert_eq!(menu.column(), 0);
    for _ in 0..5 {
        menu.move_down();
    }
    assert_eq!(menu.row(), OptionsRow::Autopilot);
    menu.move_right(&mut autopilot);
    assert!(!autopilot);
    menu.move_left(&mut autopilot);
    assert!(autopilot);
}

#[test]
fn test_confirm_actions() {
    let mut menu = OptionsMenu::default();
    let mut bindings = Bindings::default();
    let mut autopilot = true;
    assert_eq!(
        menu.confirm(&mut bindings, &mut autopilot),
        OptionsOutcome::Capture
    );
    assert!(menu.is_capturing());
    menu.capture_key(KEY_A, &mut bindings, ESC);
    for _ in 0..5 {
        menu.move_down();
    }
    assert_eq!(
        menu.confirm(&mut bindings, &mut autopilot),
        OptionsOutcome::Changed
    );
    assert!(!autopilot);
    menu.move_down();
    bindings.set(0, Action::Up, KEY_B);
    assert_eq!(
        menu.confirm(&mut bindings, &mut autopilot),
        OptionsOutcome::Changed
    );
    assert_eq!(bindings, Bindings::default());
    menu.move_down();
    assert_eq!(
        menu.confirm(&mut bindings, &mut autopilot),
        OptionsOutcome::Back
    );
}

#[test]
fn test_capture_key_binds_and_cancels() {
    let mut menu = OptionsMenu::default();
    let mut bindings = Bindings::default();
    let mut autopilot = true;
    assert_eq!(
        menu.capture_key(KEY_A, &mut bindings, ESC),
        CaptureResult::Ignored
    );
    menu.confirm(&mut bindings, &mut autopilot);
    assert_eq!(
        menu.capture_key(ESC, &mut bindings, ESC),
        CaptureResult::Cancelled
    );
    assert_eq!(bindings, Bindings::default());
    menu.confirm(&mut bindings, &mut autopilot);
    assert_eq!(
        menu.capture_key(KEY_A, &mut bindings, ESC),
        CaptureResult::Bound(KEY_A)
    );
    assert_eq!(bindings.players[0].up, KEY_A);
    assert!(!menu.is_capturing());
}

#[test]
fn test_hints() {
    let mut menu = OptionsMenu::default();
    let mut bindings = Bindings::default();
    let mut autopilot = true;
    assert_eq!(menu.hint(), None);
    for _ in 0..5 {
        menu.move_down();
    }
    assert_eq!(
        menu.hint(),
        Some(String::from("cpu drives players who stay idle"))
    );
    menu.move_up();
    assert_eq!(menu.row(), OptionsRow::Action(Action::Fire));
    menu.confirm(&mut bindings, &mut autopilot);
    assert_eq!(
        menu.hint(),
        Some(String::from("press new key for Ⅰp fire  esc cancel"))
    );
}

#[test]
fn test_cursor_positions() {
    let mut menu = OptionsMenu::default();
    assert_eq!(menu.cursor(), (100, 72));
    menu.hover(OptionsRow::Action(Action::Up), 1);
    assert_eq!(menu.cursor(), (164, 72));
    menu.hover(OptionsRow::Autopilot, 0);
    assert_eq!(menu.cursor(), (108, 172));
    menu.hover(OptionsRow::Reset, 0);
    assert_eq!(menu.cursor(), (20, 192));
    menu.hover(OptionsRow::Back, 0);
    assert_eq!(menu.cursor(), (20, 208));
}

#[test]
fn test_hover_is_ignored_while_capturing() {
    let mut menu = OptionsMenu::default();
    let mut bindings = Bindings::default();
    let mut autopilot = true;
    menu.confirm(&mut bindings, &mut autopilot);
    menu.hover(OptionsRow::Back, 0);
    assert_eq!(menu.row(), OptionsRow::Action(Action::Up));
}

#[test]
fn test_click_actions() {
    let mut menu = OptionsMenu::default();
    let mut bindings = Bindings::default();
    let mut autopilot = true;
    assert_eq!(
        menu.click(
            OptionsRow::Action(Action::Left),
            1,
            &mut bindings,
            &mut autopilot
        ),
        OptionsOutcome::Capture
    );
    assert_eq!(
        menu.capture(),
        CaptureState::Capturing {
            player: 1,
            action: Action::Left
        }
    );
    assert_eq!(menu.cursor(), (164, 112));
    assert_eq!(
        menu.click(OptionsRow::Autopilot, 0, &mut bindings, &mut autopilot),
        OptionsOutcome::Changed
    );
    assert!(!autopilot);
    bindings.set(0, Action::Up, KEY_A);
    assert_eq!(
        menu.click(OptionsRow::Reset, 0, &mut bindings, &mut autopilot),
        OptionsOutcome::Changed
    );
    assert_eq!(bindings, Bindings::default());
    assert_eq!(
        menu.click(OptionsRow::Back, 0, &mut bindings, &mut autopilot),
        OptionsOutcome::Back
    );
}

#[test]
fn test_conflicts_are_advisory() {
    let mut bindings = Bindings::default();
    assert!(bindings.duplicate_codes().is_empty());
    let mut menu = OptionsMenu::default();
    let mut autopilot = true;
    let existing = bindings.players[0].down;
    menu.confirm(&mut bindings, &mut autopilot);
    menu.capture_key(existing, &mut bindings, ESC);
    assert!(bindings.duplicate_codes().contains(&existing));
}
