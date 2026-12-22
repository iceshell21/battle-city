//! Screen routes and navigation history.
//!
//! The native app has no URL: the route is an in-process state with the same
//! screens, defaults and canonical redirects as the original hash router.
//! Stage names are opaque strings used raw, without URL escaping.

use bevy::prelude::*;

/// One gallery tab, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GalleryTab {
    /// Tank sprites.
    Tanks,
    /// Text glyphs.
    Texts,
    /// Bullet demo.
    Fire,
    /// Miscellaneous sprites.
    Misc,
    /// Title scene.
    TitleScene,
    /// Statistics scene.
    Statistics,
    /// Game-over scene.
    Gameover,
    /// Version and credits.
    Info,
}

impl GalleryTab {
    /// Every tab in display order.
    pub const ALL: [Self; 8] = [
        Self::Tanks,
        Self::Texts,
        Self::Fire,
        Self::Misc,
        Self::TitleScene,
        Self::Statistics,
        Self::Gameover,
        Self::Info,
    ];

    /// Name used in routes.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tanks => "tanks",
            Self::Texts => "texts",
            Self::Fire => "fire",
            Self::Misc => "misc",
            Self::TitleScene => "title-scene",
            Self::Statistics => "statistics",
            Self::Gameover => "gameover",
            Self::Info => "info",
        }
    }

    /// Tab by name.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.name() == name)
    }
}

/// Stage-list tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StageListTab {
    /// Built-in stages.
    #[default]
    Default,
    /// User stages.
    Custom,
}

/// Editor view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorView {
    /// Stage settings.
    Config,
    /// Map painting.
    Map,
}

/// Lobby view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyView {
    /// Room list.
    List,
    /// Create a room.
    Create,
    /// Inside a room.
    Room,
}

/// Screen route of the application.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Route {
    /// Title screen; also every unknown route.
    #[default]
    Title,
    /// Stage carousel.
    ChooseStage {
        /// Selected stage, if any.
        stage_name: Option<String>,
        /// Two-player flag.
        multi: bool,
    },
    /// Running battle.
    Battle {
        /// Selected stage, if any.
        stage_name: Option<String>,
        /// Two-player flag.
        multi: bool,
    },
    /// End-of-game screen.
    GameOver {
        /// Two-player flag.
        multi: bool,
    },
    /// Stage list.
    StageList {
        /// Selected tab, if any.
        tab: Option<StageListTab>,
        /// Selected page, if any.
        page: Option<u32>,
    },
    /// Stage editor.
    Editor {
        /// Selected view, if any.
        view: Option<EditorView>,
    },
    /// Sprite and scene gallery.
    Gallery {
        /// Selected tab, if any.
        tab: Option<GalleryTab>,
    },
    /// Key bindings and settings.
    Options,
    /// LAN lobby.
    Lobby {
        /// Selected view.
        view: LobbyView,
    },
}

/// Screen selected by a route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenKind {
    /// Title screen.
    Title,
    /// Stage carousel.
    ChooseStage,
    /// Running battle.
    Battle,
    /// End-of-game screen.
    GameOver,
    /// Stage list.
    StageList,
    /// Stage editor.
    Editor,
    /// Sprite gallery.
    Gallery,
    /// Key bindings and settings.
    Options,
    /// LAN lobby.
    Lobby,
}

impl Route {
    /// Screen this route dispatches to.
    pub fn screen(&self) -> ScreenKind {
        match self {
            Self::Title => ScreenKind::Title,
            Self::ChooseStage { .. } => ScreenKind::ChooseStage,
            Self::Battle { .. } => ScreenKind::Battle,
            Self::GameOver { .. } => ScreenKind::GameOver,
            Self::StageList { .. } => ScreenKind::StageList,
            Self::Editor { .. } => ScreenKind::Editor,
            Self::Gallery { .. } => ScreenKind::Gallery,
            Self::Options => ScreenKind::Options,
            Self::Lobby { .. } => ScreenKind::Lobby,
        }
    }

    /// Parses a route from a hash-like string such as `#/stage/3?multi-players`.
    ///
    /// Never fails: empty or unknown heads become the title, invalid
    /// parameters become `None` or the documented default, and segments
    /// beyond the third are ignored. Segments are used raw (no percent
    /// decoding) because the native side has no URL.
    pub fn parse(hash: &str) -> Self {
        let text = hash.strip_prefix('#').unwrap_or(hash);
        let (path, query) = match text.split_once('?') {
            Some((path, query)) => (path, query),
            None => (text, ""),
        };
        let segments: Vec<&str> = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .collect();
        let head = segments.first().copied().unwrap_or("");
        let first = segments.get(1).copied();
        let second = segments.get(2).copied();
        let multi = query == "multi-players";
        match head {
            "choose" => Self::ChooseStage {
                stage_name: first.map(str::to_string),
                multi,
            },
            "stage" => Self::Battle {
                stage_name: first.map(str::to_string),
                multi,
            },
            "gameover" => Self::GameOver { multi },
            "list" => Self::StageList {
                tab: match first {
                    Some("default") => Some(StageListTab::Default),
                    Some("custom") => Some(StageListTab::Custom),
                    _ => None,
                },
                page: second.and_then(parse_page),
            },
            "editor" => Self::Editor {
                view: match first {
                    Some("config") => Some(EditorView::Config),
                    Some("map") => Some(EditorView::Map),
                    _ => None,
                },
            },
            "gallery" => Self::Gallery {
                tab: first.and_then(GalleryTab::from_name),
            },
            "options" => Self::Options,
            "lobby" => Self::Lobby {
                view: match first {
                    Some("create") => LobbyView::Create,
                    Some("room") => LobbyView::Room,
                    _ => LobbyView::List,
                },
            },
            _ => Self::Title,
        }
    }

    /// Canonical redirect of this route, if it is not displayable.
    ///
    /// `stages` are the known stage names in display order and `last_game`
    /// tells whether a finished game exists. An empty stage list has no
    /// redirect (the original would crash; the native side stays on the
    /// current route instead).
    pub fn redirect(&self, stages: &[String], last_game: bool) -> Option<Self> {
        match self {
            Self::ChooseStage { stage_name, multi } => {
                if stage_name
                    .as_ref()
                    .is_some_and(|name| stages.contains(name))
                {
                    return None;
                }
                stages.first().map(|first| Self::ChooseStage {
                    stage_name: Some(first.clone()),
                    multi: *multi,
                })
            }
            Self::Battle { stage_name, multi } => {
                if stage_name
                    .as_ref()
                    .is_some_and(|name| stages.contains(name))
                {
                    return None;
                }
                stages.first().map(|first| Self::Battle {
                    stage_name: Some(first.clone()),
                    multi: *multi,
                })
            }
            Self::StageList { tab, page } => {
                if tab.is_some() && page.is_some() {
                    return None;
                }
                Some(Self::StageList {
                    tab: Some(tab.unwrap_or(StageListTab::Default)),
                    page: Some(1),
                })
            }
            Self::Editor { view } => view.is_none().then_some(Self::Editor {
                view: Some(EditorView::Config),
            }),
            Self::Gallery { tab } => tab.is_none().then_some(Self::Gallery {
                tab: Some(GalleryTab::Tanks),
            }),
            Self::GameOver { .. } => (!last_game).then_some(Self::Title),
            _ => None,
        }
    }
}

/// Initial route of the application: the `BC_ROUTE` deep link when present,
/// the first stage battle otherwise.
///
/// Starting directly in the battle is a temporary demo default until the
/// title screen is displayed in the app; the native app has no address bar,
/// so `BC_ROUTE` stays the way to open any other route from outside.
pub fn initial_route(value: Option<&str>) -> Route {
    match value {
        Some(text) => Route::parse(text),
        None => Route::Battle {
            stage_name: Some(String::from("1")),
            multi: false,
        },
    }
}

/// Parses a page number with the original `Number` semantics: a finite
/// integer of at least one.
fn parse_page(text: &str) -> Option<u32> {
    let value: f64 = text.trim().parse().ok()?;
    if !value.is_finite() || value < 1.0 || value.fract() != 0.0 || value > f64::from(u32::MAX) {
        return None;
    }
    Some(value as u32)
}

/// Route stack with push, replace and back semantics.
#[derive(Resource, Debug)]
pub struct RouteHistory {
    stack: Vec<Route>,
    revision: u64,
}

impl RouteHistory {
    /// Creates a history holding one initial route.
    pub fn new(route: Route) -> Self {
        Self {
            stack: vec![route],
            revision: 0,
        }
    }

    /// The route currently shown.
    pub fn current(&self) -> Option<&Route> {
        self.stack.last()
    }

    /// Revision counter, bumped on every navigation; consumers re-read the
    /// route only when it changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Pushes a new entry.
    pub fn push(&mut self, route: Route) {
        self.stack.push(route);
        self.revision += 1;
    }

    /// Replaces the current entry, keeping the stack length.
    pub fn replace(&mut self, route: Route) {
        if let Some(last) = self.stack.last_mut() {
            *last = route;
        } else {
            self.stack.push(route);
        }
        self.revision += 1;
    }

    /// Returns to the previous entry; false when there is none.
    pub fn back(&mut self) -> bool {
        if self.stack.len() <= 1 {
            return false;
        }
        self.stack.pop();
        self.revision += 1;
        true
    }
}

impl Default for RouteHistory {
    fn default() -> Self {
        Self::new(Route::Title)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/route.rs"]
mod tests;
