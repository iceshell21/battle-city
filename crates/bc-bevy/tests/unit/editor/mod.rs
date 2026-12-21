use super::*;
use crate::input::{PLAYER_1_CONTROLS, PLAYER_2_CONTROLS};
use crate::render::ui::TextKey;

fn editor(view: EditorView) -> Editor {
    Editor::new(view, None, vec![PLAYER_1_CONTROLS, PLAYER_2_CONTROLS]).expect("editor")
}

#[test]
fn test_initial_state() {
    let map = editor(EditorView::Map);
    assert_eq!(map.focus, Focus::Map { t: MAP_CENTER });
    assert_eq!(map.item_type, MapItemType::Empty);
    assert_eq!(map.brick_hex, 0xf);
    assert_eq!(map.steel_hex, 0xf);
    assert_eq!(map.hovered, None);
    assert!(!map.editing_name);
    let config = editor(EditorView::Config);
    assert_eq!(config.focus, Focus::Config { field: 0 });
}

#[test]
fn test_focus_normalization() {
    let mut editor = editor(EditorView::Map);
    editor.focus = Focus::Config { field: 3 };
    assert_eq!(editor.current_focus(), Focus::Map { t: MAP_CENTER });
    editor.focus = Focus::Map { t: 20 };
    assert_eq!(editor.current_focus(), Focus::Map { t: 20 });
    assert_eq!(editor.last_map_block, 20);

    editor.view = EditorView::Config;
    editor.focus = Focus::Map { t: 5 };
    assert_eq!(editor.current_focus(), Focus::Config { field: 0 });

    editor.view = EditorView::Map;
    editor.item_type = MapItemType::Empty;
    editor.focus = Focus::Shape {
        target: ShapeTarget::Fill,
    };
    assert_eq!(
        editor.normalized_focus(),
        Focus::Tools {
            tool: MapItemType::Empty
        }
    );
}

#[test]
fn test_paint_rules() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    editor.brick_hex = 0b0101;
    editor.paint(Some(0));
    assert_eq!(
        editor.stage.items[0],
        MapItem {
            kind: MapItemType::Brick,
            hex: 0b0101
        }
    );
    let before = editor.stage.items[0];
    editor.paint(Some(0));
    assert_eq!(editor.stage.items[0], before);
    editor.paint(None);
}

#[test]
fn test_paint_eagle_is_unique() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Eagle;
    editor.paint(Some(1));
    editor.paint(Some(2));
    assert_eq!(editor.stage.items[1], MapItem::EMPTY);
    assert_eq!(editor.stage.items[2].kind, MapItemType::Eagle);
}

#[test]
fn test_number_brush() {
    let mut editor = editor(EditorView::Map);
    assert!(editor.number_brush(1));
    assert_eq!(editor.item_type, MapItemType::Empty);
    assert!(editor.number_brush(7));
    assert_eq!(editor.item_type, MapItemType::Eagle);
    assert!(!editor.number_brush(0));
    assert!(!editor.number_brush(8));
    editor.view = EditorView::Config;
    assert!(!editor.number_brush(2));
}

#[test]
fn test_map_navigation() {
    let mut editor = editor(EditorView::Map);
    editor.focus = Focus::Map { t: 0 };
    editor.handle_key(MenuKey::Up);
    assert_eq!(editor.focus, Focus::Map { t: 0 });
    editor.handle_key(MenuKey::Left);
    assert_eq!(editor.focus, Focus::Map { t: 0 });
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.focus, Focus::Map { t: 1 });
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Map { t: 14 });

    editor.focus = Focus::Map { t: 12 };
    editor.handle_key(MenuKey::Right);
    assert_eq!(
        editor.focus,
        Focus::Tools {
            tool: editor.item_type
        }
    );

    editor.focus = Focus::Map { t: 168 };
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Menu { index: 1 });

    editor.focus = Focus::Map { t: 0 };
    assert_eq!(editor.handle_key(MenuKey::Back), EditorAction::Back);
}

#[test]
fn test_menu_navigation() {
    let mut editor = editor(EditorView::Map);
    editor.focus = Focus::Menu { index: 0 };
    editor.handle_key(MenuKey::Left);
    assert_eq!(editor.focus, Focus::Menu { index: 0 });
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.focus, Focus::Menu { index: 1 });
    editor.handle_key(MenuKey::Up);
    assert_eq!(
        editor.focus,
        Focus::Map {
            t: editor.last_map_block
        }
    );
    editor.focus = Focus::Menu { index: 0 };
    assert_eq!(
        editor.handle_key(MenuKey::Confirm),
        EditorAction::Navigate(EditorView::Config)
    );
    editor.focus = Focus::Menu { index: 1 };
    assert_eq!(
        editor.handle_key(MenuKey::Confirm),
        EditorAction::Navigate(EditorView::Map)
    );
    editor.focus = Focus::Menu { index: 2 };
    assert_eq!(editor.handle_key(MenuKey::Confirm), EditorAction::Save);
    editor.focus = Focus::Menu { index: 3 };
    assert_eq!(editor.handle_key(MenuKey::Confirm), EditorAction::Back);
}

#[test]
fn test_tools_navigation() {
    let mut editor = editor(EditorView::Map);
    editor.focus = Focus::Tools {
        tool: MapItemType::Empty,
    };
    editor.handle_key(MenuKey::Up);
    assert_eq!(
        editor.focus,
        Focus::Tools {
            tool: MapItemType::Empty
        }
    );
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.item_type, MapItemType::Brick);
    assert_eq!(
        editor.focus,
        Focus::Tools {
            tool: MapItemType::Brick
        }
    );
    editor.handle_key(MenuKey::Right);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(1)
        }
    );
    editor.focus = Focus::Tools {
        tool: MapItemType::River,
    };
    editor.handle_key(MenuKey::Right);
    assert_eq!(
        editor.focus,
        Focus::Tools {
            tool: MapItemType::River
        }
    );
    editor.focus = Focus::Tools {
        tool: MapItemType::Eagle,
    };
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Menu { index: 1 });
    editor.focus = Focus::Tools {
        tool: MapItemType::Brick,
    };
    editor.handle_key(MenuKey::Left);
    assert_eq!(
        editor.focus,
        Focus::Map {
            t: editor.last_map_block
        }
    );
}

#[test]
fn test_shape_navigation_and_toggle() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    editor.brick_hex = 0xf;
    editor.focus = Focus::Shape {
        target: ShapeTarget::Quadrant(1),
    };
    editor.handle_key(MenuKey::Right);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(2)
        }
    );
    editor.handle_key(MenuKey::Right);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Fill
        }
    );
    editor.handle_key(MenuKey::Left);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(2)
        }
    );
    editor.handle_key(MenuKey::Left);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(1)
        }
    );
    editor.handle_key(MenuKey::Left);
    assert_eq!(
        editor.focus,
        Focus::Tools {
            tool: MapItemType::Brick
        }
    );
    editor.focus = Focus::Shape {
        target: ShapeTarget::Quadrant(4),
    };
    editor.handle_key(MenuKey::Up);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(1)
        }
    );
    editor.focus = Focus::Shape {
        target: ShapeTarget::Quadrant(1),
    };
    editor.handle_key(MenuKey::Down);
    assert_eq!(
        editor.focus,
        Focus::Shape {
            target: ShapeTarget::Quadrant(4)
        }
    );
    editor.focus = Focus::Shape {
        target: ShapeTarget::Quadrant(1),
    };
    editor.handle_key(MenuKey::Confirm);
    assert_eq!(editor.brick_hex, 0xe);
    editor.focus = Focus::Shape {
        target: ShapeTarget::Fill,
    };
    editor.handle_key(MenuKey::Confirm);
    assert_eq!(editor.brick_hex, 0xf);
}

#[test]
fn test_config_navigation_and_adjust() {
    let mut editor = editor(EditorView::Config);
    editor.handle_key(MenuKey::Up);
    assert_eq!(editor.focus, Focus::Config { field: 0 });
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Config { field: 1 });
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.stage.difficulty, 2);
    editor.handle_key(MenuKey::Left);
    editor.handle_key(MenuKey::Left);
    assert_eq!(editor.stage.difficulty, 1);
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Config { field: 2 });
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.stage.bots[0].tank_level, TankLevel::Fast);
    editor.handle_key(MenuKey::Down);
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.stage.bots[0].count, 11);
    editor.focus = Focus::Config { field: 9 };
    editor.handle_key(MenuKey::Down);
    assert_eq!(editor.focus, Focus::Menu { index: 0 });
    editor.focus = Focus::Config { field: 0 };
    editor.handle_key(MenuKey::Confirm);
    assert!(editor.editing_name);
}

#[test]
fn test_name_editing() {
    let mut editor = editor(EditorView::Config);
    editor.begin_name_edit();
    assert!(editor.editing_name);
    editor.handle_name_key(TextKey::Char('a'));
    assert_eq!(editor.stage.name, "a");
    for _ in 0..20 {
        editor.handle_name_key(TextKey::Char('b'));
    }
    assert_eq!(editor.stage.name.chars().count(), 12);
    editor.handle_name_key(TextKey::Backspace);
    assert_eq!(editor.stage.name.chars().count(), 11);
    editor.handle_name_key(TextKey::Enter);
    assert!(!editor.editing_name);
}

#[test]
fn test_popup_owns_keys() {
    let mut editor = editor(EditorView::Map);
    editor.focus = Focus::Menu { index: 0 };
    editor.popup.alert("hi");
    editor.handle_key(MenuKey::Confirm);
    assert_eq!(editor.focus, Focus::Menu { index: 0 });
    assert!(!editor.popup.is_open());
}

#[test]
fn test_save_steps() {
    let builtin = vec![String::from("1")];
    let mut editor = editor(EditorView::Config);
    assert_eq!(
        editor.save_steps(&builtin, &[]),
        vec![SaveStep::Alert {
            message: String::from("Please enter stage name."),
            go_config: true
        }]
    );
    editor.stage.name = String::from("1");
    assert!(matches!(
        editor.save_steps(&builtin, &[]).as_slice(),
        [SaveStep::Alert {
            go_config: false,
            ..
        }]
    ));
    editor.stage.name = String::from("mine");
    editor
        .stage
        .bots
        .iter_mut()
        .for_each(|group| group.count = 0);
    assert_eq!(
        editor.save_steps(&builtin, &[]),
        vec![SaveStep::Alert {
            message: String::from("no bot."),
            go_config: false
        }]
    );
    editor.stage.bots = default_bots();
    assert_eq!(
        editor.save_steps(&builtin, &[]),
        vec![SaveStep::Alert {
            message: String::from("no eagle."),
            go_config: false
        }]
    );
    editor.stage.items[0].kind = MapItemType::Eagle;
    assert_eq!(editor.save_steps(&builtin, &[]), vec![SaveStep::Ready]);
    editor.stage.bots[0].count = 9;
    let custom = vec![String::from("mine")];
    assert_eq!(
        editor.save_steps(&builtin, &custom),
        vec![
            SaveStep::Confirm {
                message: String::from("Override existing custom stage. Continue?"),
                kind: ConfirmKind::Override
            },
            SaveStep::Confirm {
                message: String::from("total bot count is not 20. continue?"),
                kind: ConfirmKind::BotCount
            },
            SaveStep::Ready
        ]
    );
    assert!(editor.save_payload().custom);
}

#[test]
fn test_pointer_painting() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    editor.pointer_down(Some(0));
    assert!(editor.pressed);
    editor.pointer_move(Some(1));
    assert_eq!(editor.hovered, Some(1));
    assert_eq!(editor.stage.items[1].kind, MapItemType::Brick);
    editor.pointer_up(Some(2));
    assert_eq!(editor.stage.items[2].kind, MapItemType::Brick);
    assert!(!editor.pressed);
    editor.pointer_leave();
    assert_eq!(editor.hovered, None);

    editor.view = EditorView::Config;
    editor.pointer_down(Some(0));
    assert!(!editor.pressed);
}

#[test]
fn test_continuous_painting() {
    let mut editor = editor(EditorView::Map);
    editor.item_type = MapItemType::Brick;
    editor.focus = Focus::Map { t: 0 };
    editor.handle_key(MenuKey::Confirm);
    assert!(editor.painting);
    assert_eq!(editor.stage.items[0].kind, MapItemType::Brick);
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.stage.items[1].kind, MapItemType::Brick);
    editor.release_confirm();
    assert!(!editor.painting);
    editor.handle_key(MenuKey::Right);
    assert_eq!(editor.stage.items[2].kind, MapItemType::Empty);
}

#[test]
fn test_help_model() {
    let mut editor = editor(EditorView::Map);
    assert!(!editor.help.is_open());
    let sections = editor.help_sections();
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0][0].rows.len(), 6);
    assert!(editor.help_enabled());
    editor.editing_name = true;
    assert!(!editor.help_enabled());
}
