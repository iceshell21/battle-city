use super::*;

fn stages() -> Vec<String> {
    vec![String::from("1"), String::from("2")]
}

#[test]
fn test_initial_route_from_deep_link() {
    assert_eq!(
        initial_route(None),
        Route::Battle {
            stage_name: Some(String::from("1")),
            multi: false
        }
    );
    assert_eq!(initial_route(Some("")), Route::Title);
    assert_eq!(
        initial_route(Some("#/stage/2?multi-players")),
        Route::Battle {
            stage_name: Some(String::from("2")),
            multi: true
        }
    );
}

#[test]
fn test_parses_route_table() {
    assert_eq!(Route::parse(""), Route::Title);
    assert_eq!(Route::parse("#/"), Route::Title);
    assert_eq!(Route::parse("#/unknown"), Route::Title);
    assert_eq!(
        Route::parse("#/choose"),
        Route::ChooseStage {
            stage_name: None,
            multi: false
        }
    );
    assert_eq!(
        Route::parse("#/choose/3"),
        Route::ChooseStage {
            stage_name: Some(String::from("3")),
            multi: false
        }
    );
    assert_eq!(
        Route::parse("#/stage/3?multi-players"),
        Route::Battle {
            stage_name: Some(String::from("3")),
            multi: true
        }
    );
    assert_eq!(Route::parse("#/gameover"), Route::GameOver { multi: false });
    assert_eq!(
        Route::parse("#/gameover?multi-players"),
        Route::GameOver { multi: true }
    );
    assert_eq!(Route::parse("#/options"), Route::Options);
    assert_eq!(
        Route::parse("#/lobby"),
        Route::Lobby {
            view: LobbyView::List
        }
    );
    assert_eq!(
        Route::parse("#/lobby/create"),
        Route::Lobby {
            view: LobbyView::Create
        }
    );
    assert_eq!(
        Route::parse("#/lobby/room"),
        Route::Lobby {
            view: LobbyView::Room
        }
    );
}

#[test]
fn test_multi_flag_is_exact() {
    for hash in [
        "#/choose/3?multi-players=1",
        "#/choose/3?Multi-players",
        "#/choose/3?multi-players&x",
    ] {
        assert!(
            matches!(Route::parse(hash), Route::ChooseStage { multi: false, .. }),
            "{hash}"
        );
    }
    assert!(matches!(
        Route::parse("#/choose/3?multi-players"),
        Route::ChooseStage { multi: true, .. }
    ));
}

#[test]
fn test_invalid_parameters_fall_back() {
    assert_eq!(
        Route::parse("#/list"),
        Route::StageList {
            tab: None,
            page: None
        }
    );
    assert_eq!(
        Route::parse("#/list/default/2"),
        Route::StageList {
            tab: Some(StageListTab::Default),
            page: Some(2)
        }
    );
    assert_eq!(
        Route::parse("#/list/custom/01"),
        Route::StageList {
            tab: Some(StageListTab::Custom),
            page: Some(1)
        }
    );
    for page in ["0", "-1", "1.5", "abc"] {
        assert_eq!(
            Route::parse(&format!("#/list/default/{page}")),
            Route::StageList {
                tab: Some(StageListTab::Default),
                page: None
            },
            "{page}"
        );
    }
    assert_eq!(
        Route::parse("#/list/bogus/2"),
        Route::StageList {
            tab: None,
            page: Some(2)
        }
    );
    assert_eq!(Route::parse("#/editor"), Route::Editor { view: None });
    assert_eq!(
        Route::parse("#/editor/map"),
        Route::Editor {
            view: Some(EditorView::Map)
        }
    );
    assert_eq!(Route::parse("#/editor/bogus"), Route::Editor { view: None });
    assert_eq!(Route::parse("#/gallery"), Route::Gallery { tab: None });
    assert_eq!(
        Route::parse("#/gallery/fire"),
        Route::Gallery {
            tab: Some(GalleryTab::Fire)
        }
    );
    assert_eq!(
        Route::parse("#/gallery/bogus"),
        Route::Gallery { tab: None }
    );
}

#[test]
fn test_ignores_extra_segments() {
    assert_eq!(
        Route::parse("#/choose/x/y/z"),
        Route::ChooseStage {
            stage_name: Some(String::from("x")),
            multi: false
        }
    );
}

#[test]
fn test_gallery_tabs_in_display_order() {
    let names: Vec<&str> = GalleryTab::ALL.iter().map(|tab| tab.name()).collect();
    assert_eq!(
        names,
        vec![
            "tanks",
            "texts",
            "fire",
            "misc",
            "title-scene",
            "statistics",
            "gameover",
            "info"
        ]
    );
    for tab in GalleryTab::ALL {
        assert_eq!(GalleryTab::from_name(tab.name()), Some(tab));
    }
    assert_eq!(GalleryTab::from_name("bogus"), None);
}

#[test]
fn test_redirects_invalid_stage() {
    let choose = Route::ChooseStage {
        stage_name: None,
        multi: true,
    };
    assert_eq!(
        choose.redirect(&stages(), false),
        Some(Route::ChooseStage {
            stage_name: Some(String::from("1")),
            multi: true
        })
    );
    let unknown = Route::Battle {
        stage_name: Some(String::from("9")),
        multi: false,
    };
    assert_eq!(
        unknown.redirect(&stages(), false),
        Some(Route::Battle {
            stage_name: Some(String::from("1")),
            multi: false
        })
    );
    let valid = Route::Battle {
        stage_name: Some(String::from("2")),
        multi: false,
    };
    assert_eq!(valid.redirect(&stages(), false), None);
    let no_stages: Vec<String> = Vec::new();
    assert_eq!(choose.redirect(&no_stages, false), None);
}

#[test]
fn test_redirects_incomplete_screens() {
    assert_eq!(
        Route::StageList {
            tab: None,
            page: Some(3)
        }
        .redirect(&stages(), false),
        Some(Route::StageList {
            tab: Some(StageListTab::Default),
            page: Some(1)
        })
    );
    assert_eq!(
        Route::StageList {
            tab: Some(StageListTab::Custom),
            page: Some(3)
        }
        .redirect(&stages(), false),
        None
    );
    assert_eq!(
        Route::Editor { view: None }.redirect(&stages(), false),
        Some(Route::Editor {
            view: Some(EditorView::Config)
        })
    );
    assert_eq!(
        Route::Gallery { tab: None }.redirect(&stages(), false),
        Some(Route::Gallery {
            tab: Some(GalleryTab::Tanks)
        })
    );
    assert_eq!(
        Route::GameOver { multi: false }.redirect(&stages(), false),
        Some(Route::Title)
    );
    assert_eq!(
        Route::GameOver { multi: false }.redirect(&stages(), true),
        None
    );
    assert_eq!(Route::Options.redirect(&stages(), false), None);
    assert_eq!(Route::Title.redirect(&stages(), false), None);
}

#[test]
fn test_screen_dispatch() {
    let cases = [
        (Route::Title, ScreenKind::Title),
        (
            Route::ChooseStage {
                stage_name: None,
                multi: false,
            },
            ScreenKind::ChooseStage,
        ),
        (
            Route::Battle {
                stage_name: None,
                multi: false,
            },
            ScreenKind::Battle,
        ),
        (Route::GameOver { multi: false }, ScreenKind::GameOver),
        (
            Route::StageList {
                tab: None,
                page: None,
            },
            ScreenKind::StageList,
        ),
        (Route::Editor { view: None }, ScreenKind::Editor),
        (Route::Gallery { tab: None }, ScreenKind::Gallery),
        (Route::Options, ScreenKind::Options),
        (
            Route::Lobby {
                view: LobbyView::List,
            },
            ScreenKind::Lobby,
        ),
    ];
    for (route, screen) in cases {
        assert_eq!(route.screen(), screen, "{route:?}");
    }
}

#[test]
fn test_history_push_replace_back() {
    let mut history = RouteHistory::new(Route::Title);
    assert_eq!(history.current(), Some(&Route::Title));
    assert_eq!(history.revision(), 0);
    history.push(Route::Options);
    assert_eq!(history.current(), Some(&Route::Options));
    assert_eq!(history.revision(), 1);
    history.replace(Route::Gallery {
        tab: Some(GalleryTab::Fire),
    });
    assert_eq!(
        history.current(),
        Some(&Route::Gallery {
            tab: Some(GalleryTab::Fire)
        })
    );
    assert_eq!(history.revision(), 2);
    assert!(history.back());
    assert_eq!(history.current(), Some(&Route::Title));
    assert_eq!(history.revision(), 3);
    assert!(!history.back());
    assert_eq!(history.revision(), 3);
}
