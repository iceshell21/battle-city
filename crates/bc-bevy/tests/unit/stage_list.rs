use super::*;
use bc_core::map::StageRegistry;

fn sample(name: &str) -> RawStageConfig {
    let registry = StageRegistry::builtin().expect("built-in stages");
    let mut stage = registry.stages()[0].clone();
    stage.name = String::from(name);
    stage
}

fn samples(count: usize) -> Vec<RawStageConfig> {
    (0..count)
        .map(|index| sample(&format!("stage-{index}")))
        .collect()
}

fn screen() -> StageList {
    StageList::new(StageListTab::Default, 1)
}

fn pixel_at(canvas: &PixelCanvas, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * canvas.width() + x) * 4) as usize;
    let mut pixel = [0; 4];
    pixel.copy_from_slice(&canvas.pixels()[index..index + 4]);
    pixel
}

#[test]
fn test_pagination() {
    let stages = samples(7);
    assert_eq!(StageList::max_page(0), 1);
    assert_eq!(StageList::max_page(6), 1);
    assert_eq!(StageList::max_page(7), 2);
    let screen = StageList::new(StageListTab::Default, 1);
    assert_eq!(screen.page_stages(&stages).len(), 6);
    let second = StageList::new(StageListTab::Default, 2);
    assert_eq!(second.page_stages(&stages).len(), 1);
    let beyond = StageList::new(StageListTab::Default, 9);
    assert!(beyond.page_stages(&stages).is_empty());
    assert_eq!(StageList::new(StageListTab::Default, 0).page, 1);
}

#[test]
fn test_focus_reconciliation() {
    let screen = StageList {
        focus: Focus::Cards {
            index: 5,
            action: Some(2),
        },
        ..screen()
    };
    assert_eq!(screen.current(0), Focus::Menu { index: 0 });
    assert_eq!(
        screen.current(2),
        Focus::Cards {
            index: 1,
            action: None
        }
    );
    let page = samples(2);
    assert_eq!(
        screen.focused_stage(&page).map(|stage| stage.name.clone()),
        Some(String::from("stage-1"))
    );
}

#[test]
fn test_tabs_keys() {
    let mut screen = screen();
    screen.focus = Focus::Tabs;
    assert_eq!(
        screen.handle_key(MenuKey::Right, &samples(3)),
        StageListAction::SwitchTab(StageListTab::Custom)
    );
    assert_eq!(screen.tab, StageListTab::Custom);
    assert_eq!(
        screen.handle_key(MenuKey::Left, &samples(3)),
        StageListAction::SwitchTab(StageListTab::Default)
    );
    screen.focus = Focus::Tabs;
    screen.handle_key(MenuKey::Down, &samples(3));
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 0,
            action: None
        }
    );
    screen.focus = Focus::Tabs;
    screen.handle_key(MenuKey::Down, &[]);
    assert_eq!(screen.focus, Focus::Menu { index: 0 });
    assert_eq!(screen.handle_key(MenuKey::Back, &[]), StageListAction::Back);
}

#[test]
fn test_cards_keys() {
    let stages = samples(7);
    let mut screen = screen();
    screen.focus = Focus::Cards {
        index: 0,
        action: None,
    };
    screen.handle_key(MenuKey::Left, &stages);
    assert_eq!(screen.page, 1);
    screen.handle_key(MenuKey::Right, &stages);
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 1,
            action: None
        }
    );
    screen.handle_key(MenuKey::Up, &stages);
    assert_eq!(screen.focus, Focus::Tabs);
    screen.focus = Focus::Cards {
        index: 3,
        action: None,
    };
    screen.handle_key(MenuKey::Down, &stages);
    assert_eq!(screen.focus, Focus::Menu { index: 0 });
    screen.focus = Focus::Cards {
        index: 3,
        action: None,
    };
    screen.handle_key(MenuKey::Up, &stages);
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 0,
            action: None
        }
    );

    let mut paged = screen_list_page_two();
    assert_eq!(
        paged.handle_key(MenuKey::Left, &stages),
        StageListAction::Page(1)
    );
    assert_eq!(
        paged.focus,
        Focus::Cards {
            index: 2,
            action: None
        }
    );
}

fn screen_list_page_two() -> StageList {
    let mut screen = StageList::new(StageListTab::Default, 2);
    screen.focus = Focus::Cards {
        index: 0,
        action: None,
    };
    screen
}

#[test]
fn test_action_row_keys() {
    let stages = samples(3);
    let mut screen = screen();
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(0),
    };
    screen.handle_key(MenuKey::Right, &stages);
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 0,
            action: Some(1)
        }
    );
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Play {
            stage_name: String::from("stage-0"),
            multi: true
        }
    );
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(0),
    };
    assert!(matches!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Play { multi: false, .. }
    ));
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(3),
    };
    assert!(matches!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Download(_)
    ));
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(1),
    };
    screen.handle_key(MenuKey::Up, &stages);
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 0,
            action: None
        }
    );
}

#[test]
fn test_delete_needs_confirmation() {
    let stages = samples(2);
    let mut screen = StageList::new(StageListTab::Custom, 1);
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(3),
    };
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::None
    );
    assert!(screen.popup.is_open());
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::None
    );
    assert!(!screen.popup.is_open(), "the default is no");
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(3),
    };
    screen.handle_key(MenuKey::Confirm, &stages);
    screen.handle_key(MenuKey::Right, &stages);
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Delete(String::from("stage-0"))
    );
}

#[test]
fn test_menu_keys() {
    let stages = samples(7);
    let mut screen = screen();
    screen.focus = Focus::Menu { index: 0 };
    screen.handle_key(MenuKey::Left, &stages);
    assert_eq!(screen.focus, Focus::Menu { index: 0 });
    screen.handle_key(MenuKey::Right, &stages);
    assert_eq!(screen.focus, Focus::Menu { index: 1 });
    screen.handle_key(MenuKey::Up, &stages);
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 3,
            action: None
        }
    );
    screen.focus = Focus::Menu { index: 0 };
    screen.handle_key(MenuKey::Up, &samples(2));
    assert_eq!(
        screen.focus,
        Focus::Cards {
            index: 0,
            action: None
        }
    );
    screen.focus = Focus::Menu { index: 0 };
    screen.handle_key(MenuKey::Up, &[]);
    assert_eq!(screen.focus, Focus::Tabs);
    screen.focus = Focus::Menu { index: 0 };
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::OpenEditor
    );
    screen.focus = Focus::Menu { index: 1 };
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Upload
    );
    screen.focus = Focus::Menu { index: 2 };
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &stages),
        StageListAction::Back
    );
}

#[test]
fn test_edit_rejects_too_many_groups() {
    let mut stage = sample("heavy");
    stage.bots = vec![String::from("1*basic"); 5];
    let mut screen = screen();
    screen.focus = Focus::Cards {
        index: 0,
        action: Some(2),
    };
    assert_eq!(
        screen.handle_key(MenuKey::Confirm, &[stage]),
        StageListAction::Alert(String::from(TOO_MANY_GROUPS))
    );
    assert!(screen.popup.is_open());
}

#[test]
fn test_upload_validation() {
    let builtin = vec![sample("1")];
    let custom = vec![sample("mine")];
    assert_eq!(
        upload_stage("not ron", &builtin, &custom),
        UploadOutcome::Invalid
    );

    let mut stage = sample("fresh");
    let text = ron::ser::to_string(&stage).expect("serialize");
    match upload_stage(&text, &builtin, &custom) {
        UploadOutcome::Save(saved) => {
            assert_eq!(saved.name, "fresh");
            assert!(saved.custom);
        }
        other => panic!("expected save, got {other:?}"),
    }

    stage.bots = vec![String::from("1*basic"); 5];
    let text = ron::ser::to_string(&stage).expect("serialize");
    assert_eq!(
        upload_stage(&text, &builtin, &custom),
        UploadOutcome::TooManyGroups
    );

    let mut named = sample("1");
    named.custom = false;
    let text = ron::ser::to_string(&named).expect("serialize");
    assert_eq!(
        upload_stage(&text, &builtin, &custom),
        UploadOutcome::BuiltinName(String::from("1"))
    );

    let mut mine = sample("mine");
    mine.custom = false;
    let text = ron::ser::to_string(&mine).expect("serialize");
    assert!(matches!(
        upload_stage(&text, &builtin, &custom),
        UploadOutcome::ConfirmOverride(_)
    ));
}

#[test]
fn test_download_payload() {
    let stage = sample("export");
    let payload = download_payload(&stage).expect("serialize");
    let parsed: RawStageConfig = ron::from_str(&payload).expect("parse");
    assert!(!parsed.custom);
    assert_eq!(parsed.name, "export");
    assert_eq!(download_name(&stage), "stage-export.ron");
}

#[test]
fn test_renders_stage_list() {
    let registry = StageRegistry::builtin().expect("built-in stages");
    let stages = registry.stages();
    let atlas = crate::render::atlas::SpriteAtlas::default();
    let screen = StageList::new(StageListTab::Default, 1);
    let canvas = render_stage_list(&screen, stages, &atlas).expect("render");
    assert_eq!(canvas.width(), 256);
    assert_eq!(canvas.height(), 240);
    assert_eq!(pixel_at(&canvas, 250, 230), [0x33, 0x33, 0x33, 0xff]);
    let title = (8..16u32)
        .flat_map(|y| (8..56u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [255, 255, 255, 255]);
    assert!(title, "the stages title is white");
    let card = (40..92u32)
        .flat_map(|y| (25..77u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) != [0x33, 0x33, 0x33, 0xff]);
    assert!(card, "the first card preview is painted");
}

#[test]
fn test_empty_custom_page_message() {
    let atlas = crate::render::atlas::SpriteAtlas::default();
    let screen = StageList::new(StageListTab::Custom, 1);
    let canvas = render_stage_list(&screen, &[], &atlas).expect("render");
    let message = (48..56u32)
        .flat_map(|y| (8..160u32).map(move |x| (x, y)))
        .any(|(x, y)| pixel_at(&canvas, x, y) == [0x66, 0x66, 0x66, 0xff]);
    assert!(message, "the empty-list message is drawn");
}
