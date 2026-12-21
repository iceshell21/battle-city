//! Pixel UI widgets: pure models, hit areas and canvas rendering.
//!
//! The native UI is immediate-mode over the 256x240 logical canvas, so every
//! widget is plain data with an explicit state plus a draw function. Pointer
//! and key events are fed in by the owning screen; nothing here is a retained
//! DOM node.

use std::collections::BTreeMap;

use bevy::prelude::*;

use super::atlas::{MissingTexture, SpriteAtlas};
use super::draw::PixelCanvas;
use super::terrain::brick_shape;
use super::text::{
    draw_text, draw_text_half, draw_wrapped_text, supports_char, text_width, DEFAULT_LINE_SPACING,
    GLYPH_SIZE,
};
use super::ZOOM_LEVEL;

/// Logical size of a screen.
pub const SCREEN: (i32, i32) = (256, 240);

/// Default screen background.
pub const SCREEN_BACKGROUND: Color = Color::srgb_u8(0x75, 0x75, 0x75);

/// Rectangle in logical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HitArea {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
}

impl HitArea {
    /// Creates an area.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether a logical point is inside the area, edges inclusive.
    pub fn contains(&self, point: (i32, i32)) -> bool {
        (self.x..self.x + self.width).contains(&point.0)
            && (self.y..self.y + self.height).contains(&point.1)
    }

    /// The area grown by the spreads on every side.
    pub fn expanded(&self, spread_x: i32, spread_y: i32) -> Self {
        Self::new(
            self.x - spread_x,
            self.y - spread_y,
            self.width + 2 * spread_x,
            self.height + 2 * spread_y,
        )
    }
}

/// Pointer event delivered to a screen, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    /// Button pressed.
    Down(Vec2),
    /// Pointer moved.
    Move(Vec2),
    /// Button released.
    Up(Vec2),
    /// Pointer left the window.
    Leave,
}

/// Pointer state in logical screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pointer {
    position: (i32, i32),
    inside: bool,
    down: bool,
    released: bool,
}

impl Pointer {
    /// Converts window pixels to logical screen pixels.
    pub fn logical(window: Vec2) -> (i32, i32) {
        (
            (window.x / ZOOM_LEVEL).round() as i32,
            (window.y / ZOOM_LEVEL).round() as i32,
        )
    }

    /// Applies one event to the state.
    pub fn apply(&mut self, event: PointerEvent) {
        match event {
            PointerEvent::Down(window) => {
                self.position = Self::logical(window);
                self.inside = true;
                self.down = true;
            }
            PointerEvent::Move(window) => {
                self.position = Self::logical(window);
                self.inside = true;
            }
            PointerEvent::Up(window) => {
                self.position = Self::logical(window);
                self.inside = true;
                self.down = false;
                self.released = true;
            }
            PointerEvent::Leave => {
                self.inside = false;
                self.down = false;
            }
        }
    }

    /// Position in logical pixels.
    pub fn position(&self) -> (i32, i32) {
        self.position
    }

    /// Whether the pointer is over the window.
    pub fn is_inside(&self) -> bool {
        self.inside
    }

    /// Whether the button is held.
    pub fn is_down(&self) -> bool {
        self.down
    }

    /// Whether the button was released since the last frame end.
    pub fn just_released(&self) -> bool {
        self.released
    }

    /// Clears the per-frame release edge.
    pub fn end_frame(&mut self) {
        self.released = false;
    }

    /// Whether the pointer is inside an area.
    pub fn hovering(&self, area: HitArea) -> bool {
        self.inside && area.contains(self.position)
    }
}

/// Invisible clickable rectangle around a drawn area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AreaButton {
    /// Drawn area; the clickable area is this grown by the spreads.
    pub area: HitArea,
    /// Horizontal spread.
    pub spread_x: i32,
    /// Vertical spread.
    pub spread_y: i32,
}

impl AreaButton {
    /// Default horizontal spread.
    pub const DEFAULT_SPREAD_X: i32 = 2;
    /// Default vertical spread.
    pub const DEFAULT_SPREAD_Y: i32 = 1;

    /// Creates a button around a drawn area with the default spreads.
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            area: HitArea::new(x, y, width, height),
            spread_x: Self::DEFAULT_SPREAD_X,
            spread_y: Self::DEFAULT_SPREAD_Y,
        }
    }

    /// Clickable area.
    pub fn hit_area(&self) -> HitArea {
        self.area.expanded(self.spread_x, self.spread_y)
    }

    /// Whether the pointer is over the button.
    pub fn hovered(&self, pointer: &Pointer) -> bool {
        pointer.hovering(self.hit_area())
    }

    /// Whether a click completed on the button this frame.
    pub fn clicked(&self, pointer: &Pointer) -> bool {
        self.hovered(pointer) && pointer.just_released()
    }
}

/// Pink of the hover affordance.
pub const HOVER_PINK: Color = Color::srgb_u8(0xe9, 0x1e, 0x63);
/// Green of keyboard focus.
pub const FOCUS_GREEN: Color = Color::srgb_u8(0x9e, 0xd0, 0x46);
/// Gray of secondary text.
pub const GRAY_TEXT: Color = Color::srgb_u8(0x99, 0x99, 0x99);

/// Draws one-pixel rectangle outline.
pub fn outline(canvas: &mut PixelCanvas, area: HitArea, color: Color) {
    if area.width <= 0 || area.height <= 0 {
        return;
    }
    let width = area.width as u32;
    canvas.rect(area.x, area.y, width, 1, color);
    canvas.rect(area.x, area.y + area.height - 1, width, 1, color);
    let height = area.height as u32;
    canvas.rect(area.x, area.y, 1, height, color);
    canvas.rect(area.x + area.width - 1, area.y, 1, height, color);
}

/// Draws a dashed rectangle outline with a dash length.
pub fn dashed_outline(canvas: &mut PixelCanvas, area: HitArea, color: Color, dash: i32) {
    if area.width <= 0 || area.height <= 0 || dash <= 0 {
        return;
    }
    let step = dash * 2;
    let mut x = 0;
    while x < area.width {
        let length = dash.min(area.width - x) as u32;
        canvas.rect(area.x + x, area.y, length, 1, color);
        canvas.rect(area.x + x, area.y + area.height - 1, length, 1, color);
        x += step;
    }
    let mut y = 0;
    while y < area.height {
        let length = dash.min(area.height - y) as u32;
        canvas.rect(area.x, area.y + y, 1, length, color);
        canvas.rect(area.x + area.width - 1, area.y + y, 1, length, color);
        y += step;
    }
}

/// Draws the pink hover outline of an area button, or nothing.
pub fn draw_area_button(canvas: &mut PixelCanvas, button: &AreaButton, hovered: bool) {
    if hovered {
        outline(canvas, button.hit_area(), HOVER_PINK);
    }
}

/// Draws the dashed green keyboard-focus frame, inset by one pixel.
pub fn draw_focus_frame(canvas: &mut PixelCanvas, area: HitArea) {
    let inset = HitArea::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2);
    dashed_outline(canvas, inset, FOCUS_GREEN, 2);
}

/// Half-size bottom hint line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HintText {
    /// Left edge.
    pub x: i32,
    /// Top edge.
    pub y: i32,
    /// Text color.
    pub fill: Color,
}

impl Default for HintText {
    fn default() -> Self {
        Self {
            x: 8,
            y: 232,
            fill: GRAY_TEXT,
        }
    }
}

impl HintText {
    /// Draws a hint at half scale.
    pub fn draw(&self, canvas: &mut PixelCanvas, content: &str) {
        draw_text_half(canvas, content, self.x, self.y, self.fill);
    }
}

/// Fill of a hovered or focused text button.
pub const TEXT_BUTTON_HOVER_FILL: Color = Color::srgb_u8(0x86, 0x5b, 0x69);
/// Fill of a selected or pressed text button.
pub const TEXT_BUTTON_ACTIVE_FILL: Color = HOVER_PINK;
/// Default text color of a text button.
pub const TEXT_BUTTON_TEXT: Color = Color::srgb_u8(0xcc, 0xcc, 0xcc);
/// Text color of a selected text button.
pub const TEXT_BUTTON_SELECTED_TEXT: Color = Color::srgb_u8(0x33, 0x33, 0x33);

/// Visual state of a text button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextButtonState {
    /// Idle.
    Normal,
    /// Pointer over it or keyboard focus.
    Hover,
    /// Selected or pressed.
    Active,
    /// Not interactive.
    Disabled,
}

/// Outcome of feeding the pointer to a text button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextButtonAction {
    /// The pointer entered the hit rectangle.
    Hover,
    /// A click completed on the hit rectangle.
    Click,
}

/// Clickable text label with a stateful highlight.
#[derive(Debug, Clone, PartialEq)]
pub struct TextButton {
    /// Label text.
    pub content: String,
    /// Text origin.
    pub x: i32,
    /// Text origin.
    pub y: i32,
    /// Horizontal hit spread.
    pub spread_x: i32,
    /// Vertical hit spread.
    pub spread_y: i32,
    /// Normal text color.
    pub text_fill: Color,
    /// Text color when selected.
    pub selected_text_fill: Color,
    /// Whether the button is selected.
    pub selected: bool,
    /// Whether the button has keyboard focus.
    pub focused: bool,
    /// Whether the button is disabled.
    pub disabled: bool,
    /// Optional hit-rectangle stroke.
    pub stroke: Option<Color>,
    /// Whether the pointer is over it.
    pub hovered: bool,
    /// Whether the pointer holds it down.
    pub pressed: bool,
}

impl TextButton {
    /// Default horizontal spread.
    pub const DEFAULT_SPREAD_X: i32 = 4;
    /// Default vertical spread.
    pub const DEFAULT_SPREAD_Y: i32 = 2;

    /// Creates a button at a text origin.
    pub fn new(content: &str, x: i32, y: i32) -> Self {
        Self {
            content: String::from(content),
            x,
            y,
            spread_x: Self::DEFAULT_SPREAD_X,
            spread_y: Self::DEFAULT_SPREAD_Y,
            text_fill: TEXT_BUTTON_TEXT,
            selected_text_fill: TEXT_BUTTON_SELECTED_TEXT,
            selected: false,
            focused: false,
            disabled: false,
            stroke: None,
            hovered: false,
            pressed: false,
        }
    }

    /// Hit rectangle: the text expanded by the spreads.
    pub fn hit_rect(&self) -> HitArea {
        HitArea::new(
            self.x - self.spread_x,
            self.y - self.spread_y,
            text_width(&self.content) + 2 * self.spread_x,
            GLYPH_SIZE + 2 * self.spread_y,
        )
    }

    /// Current visual state.
    pub fn state(&self) -> TextButtonState {
        if self.disabled {
            TextButtonState::Disabled
        } else if self.selected || self.pressed {
            TextButtonState::Active
        } else if self.hovered || self.focused {
            TextButtonState::Hover
        } else {
            TextButtonState::Normal
        }
    }

    /// Text color of the current state.
    pub fn text_color(&self) -> Color {
        if self.disabled {
            return self.text_fill.with_alpha(0.3);
        }
        if self.selected {
            return self.selected_text_fill;
        }
        self.text_fill
    }

    /// Feeds the pointer state; returns the hover or click action.
    pub fn update(&mut self, pointer: &Pointer) -> Option<TextButtonAction> {
        let inside = pointer.hovering(self.hit_rect());
        let was_hovered = self.hovered;
        self.hovered = inside;
        self.pressed = inside && pointer.is_down();
        if inside && !was_hovered {
            return Some(TextButtonAction::Hover);
        }
        if inside && !self.disabled && pointer.just_released() {
            return Some(TextButtonAction::Click);
        }
        None
    }

    /// Draws the hit rectangle (fill and optional dashed stroke) and the label.
    pub fn draw(&self, canvas: &mut PixelCanvas) {
        let area = self.hit_rect();
        let fill = match self.state() {
            TextButtonState::Active => Some(TEXT_BUTTON_ACTIVE_FILL),
            TextButtonState::Hover => Some(TEXT_BUTTON_HOVER_FILL),
            TextButtonState::Normal | TextButtonState::Disabled => None,
        };
        if let Some(fill) = fill {
            canvas.rect(area.x, area.y, area.width as u32, area.height as u32, fill);
        }
        if let Some(stroke) = self.stroke {
            dashed_outline(canvas, area, stroke, 2);
        }
        draw_text(canvas, &self.content, self.x, self.y, self.text_color());
    }
}

/// Key delivered to a text input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKey {
    /// Printable character.
    Char(char),
    /// Remove the last character.
    Backspace,
    /// Finish editing.
    Enter,
    /// Cancel editing.
    Escape,
}

/// Effect requested by a text input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextInputAction {
    /// The field gained or lost focus.
    FocusChanged(bool),
    /// The value changed to the given string.
    Changed(String),
}

/// Pink of the input border.
const INPUT_BORDER: Color = Color::srgba_u8(0xe9, 0x1e, 0x63, 51);
/// Orange of the focused caret.
const INPUT_CARET: Color = Color::srgb_u8(0xfe, 0xac, 0x4e);
/// Gray of the input value.
const INPUT_TEXT: Color = Color::srgb_u8(0xcc, 0xcc, 0xcc);

/// Controlled single-line text field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInput {
    /// Text origin.
    pub x: i32,
    /// Text origin.
    pub y: i32,
    /// Maximum character count.
    pub max_length: usize,
    /// Current value, owned by the parent.
    pub value: String,
    /// Whether the field receives keys.
    pub focused: bool,
}

impl TextInput {
    /// Creates an unfocused field.
    pub fn new(x: i32, y: i32, max_length: usize) -> Self {
        Self {
            x,
            y,
            max_length,
            value: String::new(),
            focused: false,
        }
    }

    /// Whether the field consumes every key.
    pub fn consumes_keys(&self) -> bool {
        self.focused
    }

    /// Focuses the field.
    pub fn focus(&mut self) -> TextInputAction {
        self.focused = true;
        TextInputAction::FocusChanged(true)
    }

    /// Blurs the field.
    pub fn blur(&mut self) -> TextInputAction {
        self.focused = false;
        TextInputAction::FocusChanged(false)
    }

    /// Handles one key while focused; `None` when unfocused or when a key is
    /// consumed without changing anything.
    pub fn handle_key(&mut self, key: TextKey) -> Option<TextInputAction> {
        if !self.focused {
            return None;
        }
        match key {
            TextKey::Enter => Some(self.blur()),
            TextKey::Escape => Some(self.blur()),
            TextKey::Backspace => {
                self.value.pop();
                Some(TextInputAction::Changed(self.value.clone()))
            }
            TextKey::Char(character) => {
                if !supports_char(character) || self.value.chars().count() >= self.max_length {
                    return None;
                }
                self.value.push(character);
                Some(TextInputAction::Changed(self.value.clone()))
            }
        }
    }

    /// Draws the border, the value and the caret.
    pub fn draw(&self, canvas: &mut PixelCanvas) {
        let area = HitArea::new(
            self.x - 2,
            self.y - 2,
            self.max_length as i32 * GLYPH_SIZE + 4,
            12,
        );
        outline(canvas, area, INPUT_BORDER);
        draw_text(canvas, &self.value, self.x, self.y, INPUT_TEXT);
        if self.focused {
            let caret_x = self.x + self.value.chars().count() as i32 * GLYPH_SIZE;
            canvas.rect(caret_x, self.y - 2, 1, 11, INPUT_CARET);
        }
    }
}

/// Pink panel of the popups.
pub const POPUP_PINK: Color = Color::srgb_u8(0xe9, 0x1e, 0x63);
/// Dark text on the popup panel.
pub const POPUP_TEXT: Color = Color::srgb_u8(0x33, 0x33, 0x33);
/// Maximum characters per popup line.
pub const POPUP_WRAP: usize = 22;
/// Panel rectangle of a popup, in screen pixels.
pub const POPUP_PANEL: HitArea = HitArea::new(32, 64, 192, 64);

/// Key delivered to an open popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupKey {
    /// Move up.
    Up,
    /// Move down.
    Down,
    /// Focus the previous choice.
    Left,
    /// Focus the next choice.
    Right,
    /// Activate the focused choice.
    Confirm,
    /// Cancel.
    Back,
}

/// Outcome of a closed popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupResult {
    /// The alert was acknowledged.
    Ok,
    /// The confirm answer was yes.
    Yes,
    /// The confirm answer was no.
    No,
    /// The popup was cancelled with back.
    Cancel,
}

/// Focus of a confirm popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PopupFocus {
    /// The safe choice, focused first.
    #[default]
    No,
    /// The affirmative choice.
    Yes,
}

/// Kind of popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopupKind {
    /// Message with one OK button.
    Alert,
    /// Message with no/yes buttons.
    Confirm,
}

/// One open alert or confirm popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Popup {
    kind: PopupKind,
    message: String,
    focus: PopupFocus,
}

/// OK button of an alert.
fn ok_button() -> TextButton {
    let mut button = TextButton::new("OK", 192, 108);
    button.text_fill = POPUP_TEXT;
    button.focused = true;
    button
}

/// `no` button of a confirm.
fn no_button() -> TextButton {
    let mut button = TextButton::new("no", 160, 104);
    button.text_fill = POPUP_TEXT;
    button
}

/// `yes` button of a confirm.
fn yes_button() -> TextButton {
    let mut button = TextButton::new("yes", 184, 104);
    button.text_fill = POPUP_TEXT;
    button
}

impl Popup {
    /// Creates an alert popup.
    pub fn alert(message: &str) -> Self {
        Self {
            kind: PopupKind::Alert,
            message: String::from(message),
            focus: PopupFocus::No,
        }
    }

    /// Creates a confirm popup with `no` focused.
    pub fn confirm(message: &str) -> Self {
        Self {
            kind: PopupKind::Confirm,
            message: String::from(message),
            focus: PopupFocus::No,
        }
    }

    /// Kind of the popup.
    pub fn kind(&self) -> PopupKind {
        self.kind
    }

    /// Message text.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Current focus of a confirm.
    pub fn focus(&self) -> PopupFocus {
        self.focus
    }

    /// Handles one key; returns the result when the popup closes.
    ///
    /// Back cancels, confirm acknowledges an alert or answers the focused
    /// choice, left/right toggle the choice of a confirm, and every other key
    /// is swallowed.
    pub fn handle_key(&mut self, key: PopupKey) -> Option<PopupResult> {
        match key {
            PopupKey::Back => Some(PopupResult::Cancel),
            PopupKey::Confirm => Some(match self.kind {
                PopupKind::Alert => PopupResult::Ok,
                PopupKind::Confirm if self.focus == PopupFocus::Yes => PopupResult::Yes,
                PopupKind::Confirm => PopupResult::No,
            }),
            PopupKey::Left | PopupKey::Right if self.kind == PopupKind::Confirm => {
                self.focus = if self.focus == PopupFocus::Yes {
                    PopupFocus::No
                } else {
                    PopupFocus::Yes
                };
                None
            }
            _ => None,
        }
    }

    /// Handles a click; returns the result when a button was hit.
    pub fn handle_click(&self, x: i32, y: i32) -> Option<PopupResult> {
        let hit = |button: &TextButton| button.hit_rect().contains((x, y));
        match self.kind {
            PopupKind::Alert => hit(&ok_button()).then_some(PopupResult::Ok),
            PopupKind::Confirm if hit(&no_button()) => Some(PopupResult::No),
            PopupKind::Confirm if hit(&yes_button()) => Some(PopupResult::Yes),
            PopupKind::Confirm => None,
        }
    }

    /// Draws the panel, the wrapped message and the buttons.
    pub fn draw(&self, canvas: &mut PixelCanvas) {
        canvas.rect(
            POPUP_PANEL.x,
            POPUP_PANEL.y,
            POPUP_PANEL.width as u32,
            POPUP_PANEL.height as u32,
            POPUP_PINK,
        );
        draw_wrapped_text(
            canvas,
            &self.message,
            40,
            72,
            POPUP_WRAP,
            DEFAULT_LINE_SPACING,
            POPUP_TEXT,
        );
        match self.kind {
            PopupKind::Alert => ok_button().draw(canvas),
            PopupKind::Confirm => {
                let mut no = no_button();
                no.focused = self.focus == PopupFocus::No;
                no.draw(canvas);
                let mut yes = yes_button();
                yes.focused = self.focus == PopupFocus::Yes;
                yes.draw(canvas);
            }
        }
    }
}

/// The single popup slot of a screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PopupState {
    popup: Option<Popup>,
}

impl PopupState {
    /// Whether a popup is open; screens must then stop handling keys.
    pub fn is_open(&self) -> bool {
        self.popup.is_some()
    }

    /// The open popup.
    pub fn popup(&self) -> Option<&Popup> {
        self.popup.as_ref()
    }

    /// Opens an alert, replacing any other popup.
    pub fn alert(&mut self, message: &str) {
        self.popup = Some(Popup::alert(message));
    }

    /// Opens a confirm, replacing any other popup and focusing `no`.
    pub fn confirm(&mut self, message: &str) {
        self.popup = Some(Popup::confirm(message));
    }

    /// Handles one key; returns the result when the popup closes.
    ///
    /// Every key is owned by the popup while it is open, so the screen must
    /// call this before its own key handling.
    pub fn handle_key(&mut self, key: PopupKey) -> Option<PopupResult> {
        let mut popup = self.popup.take()?;
        match popup.handle_key(key) {
            Some(result) => Some(result),
            None => {
                self.popup = Some(popup);
                None
            }
        }
    }

    /// Handles a click; returns the result when a button was hit.
    pub fn handle_click(&mut self, x: i32, y: i32) -> Option<PopupResult> {
        let popup = self.popup.take()?;
        match popup.handle_click(x, y) {
            Some(result) => Some(result),
            None => {
                self.popup = Some(popup);
                None
            }
        }
    }

    /// Draws the open popup, if any.
    pub fn draw(&self, canvas: &mut PixelCanvas) {
        if let Some(popup) = &self.popup {
            popup.draw(canvas);
        }
    }
}

/// Cache of painted canvases keyed by a stable id.
///
/// A canvas is painted once per id; later lookups reuse it even when the paint
/// function would produce something else, exactly like the original sprite
/// cache.
#[derive(Debug, Default, Resource)]
pub struct CanvasCache {
    entries: BTreeMap<String, PixelCanvas>,
}

impl CanvasCache {
    /// Whether an id is cached.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.contains_key(id)
    }

    /// Cached canvas of an id.
    pub fn get(&self, id: &str) -> Option<&PixelCanvas> {
        self.entries.get(id)
    }

    /// Stores a canvas under an id, replacing an existing one.
    pub fn insert(&mut self, id: &str, canvas: PixelCanvas) -> &PixelCanvas {
        self.entries.insert(String::from(id), canvas);
        self.entries.get(id).expect("just inserted")
    }

    /// Returns the canvas of an id, painting it on first use.
    pub fn get_or_paint(&mut self, id: &str, paint: impl FnOnce() -> PixelCanvas) -> &PixelCanvas {
        self.entries.entry(String::from(id)).or_insert_with(paint)
    }

    /// Number of cached entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drops every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Blue of the editor grid.
pub const GRID_BLUE: Color = Color::srgb_u8(0x46, 0x82, 0xb4);
/// Faded grid lines outside the hovered block.
pub const GRID_BLUE_FADED: Color = Color::srgba_u8(0x46, 0x82, 0xb4, 77);

/// Draws one dashed vertical line over the whole screen height.
fn dashed_vline(canvas: &mut PixelCanvas, x: i32, color: Color) {
    let mut y = 0;
    while y < SCREEN.1 {
        canvas.rect(x, y, 1, 2, color);
        y += 4;
    }
}

/// Draws one dashed horizontal line over the whole screen width.
fn dashed_hline(canvas: &mut PixelCanvas, y: i32, color: Color) {
    let mut x = 0;
    while x < SCREEN.0 {
        canvas.rect(x, y, 2, 1, color);
        x += 4;
    }
}

/// Draws the editor grid: dashed lines at every block boundary (16..208) over
/// the whole screen, with the lines bounding the hovered block at full
/// opacity and the rest faded.
///
/// `hovered` is a block index in row-major order; `None` fades every line.
pub fn draw_editor_grid(canvas: &mut PixelCanvas, hovered: Option<usize>) {
    let cell = hovered.map(|index| (index % 13, index / 13));
    for i in 1..=13 {
        let vertical = if cell.is_some_and(|(col, _)| i == col || i == col + 1) {
            GRID_BLUE
        } else {
            GRID_BLUE_FADED
        };
        dashed_vline(canvas, 16 * i as i32, vertical);
        let horizontal = if cell.is_some_and(|(_, row)| i == row || i == row + 1) {
            GRID_BLUE
        } else {
            GRID_BLUE_FADED
        };
        dashed_hline(canvas, 16 * i as i32, horizontal);
    }
}

/// Names of the terrain palette icons.
pub const TERRAIN_ICONS: [&str; 6] = ["brick", "steel", "river", "snow", "forest", "eagle"];

/// Paints one terrain palette icon, reusing the battlefield sprite painters.
pub fn terrain_icon(name: &str, atlas: &SpriteAtlas) -> Result<PixelCanvas, MissingTexture> {
    match name {
        "brick" => {
            let mut canvas = PixelCanvas::new(8, 8);
            for (dx, dy) in [(0, 0), (4, 0), (0, 4), (4, 4)] {
                let shape = brick_shape((dy / 4) as usize, (dx / 4) as usize);
                canvas.blit(atlas.canvas(&format!("brick/{shape}"))?, dx, dy);
            }
            Ok(canvas)
        }
        "steel" => Ok(atlas.canvas("steel")?.clone()),
        "river" => Ok(atlas.canvas("river/0")?.clone()),
        "snow" => Ok(atlas.canvas("snow")?.clone()),
        "forest" => Ok(atlas.canvas("forest")?.clone()),
        "eagle" => Ok(atlas.canvas("eagle/initial")?.clone()),
        other => Err(MissingTexture(String::from(other))),
    }
}

/// Draws a cached terrain icon at a position with an opacity.
pub fn draw_terrain_icon(
    canvas: &mut PixelCanvas,
    cache: &mut CanvasCache,
    atlas: &SpriteAtlas,
    name: &str,
    x: i32,
    y: i32,
    opacity: f32,
) -> Result<(), MissingTexture> {
    let id = format!("terrain/{name}");
    if !cache.contains(&id) {
        let icon = terrain_icon(name, atlas)?;
        cache.insert(&id, icon);
    }
    if let Some(icon) = cache.get(&id) {
        canvas.blit_with_opacity(icon, x, y, opacity);
    }
    Ok(())
}

/// Pointer resource in logical screen coordinates.
#[derive(Resource, Debug, Default)]
pub struct ScreenPointer {
    /// Current pointer state.
    pub pointer: Pointer,
    /// Last window-space position.
    pub window: Vec2,
}

/// Feeds cursor and mouse-button events into [`ScreenPointer`].
fn update_screen_pointer(
    mut screen: ResMut<ScreenPointer>,
    mut cursor: MessageReader<CursorMoved>,
    mut left: MessageReader<CursorLeft>,
    buttons: Res<ButtonInput<MouseButton>>,
) {
    screen.pointer.end_frame();
    for event in cursor.read() {
        screen.window = event.position;
        screen.pointer.apply(PointerEvent::Move(event.position));
    }
    let window = screen.window;
    if buttons.just_pressed(MouseButton::Left) {
        screen.pointer.apply(PointerEvent::Down(window));
    }
    if buttons.just_released(MouseButton::Left) {
        screen.pointer.apply(PointerEvent::Up(window));
    }
    if left.read().next().is_some() {
        screen.pointer.apply(PointerEvent::Leave);
    }
}

/// Pointer plugin for the pixel widgets.
#[derive(Debug, Clone, Copy, Default)]
pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ScreenPointer>()
            .add_systems(PreUpdate, update_screen_pointer);
    }
}

/// Period of the blinking prompts in milliseconds.
pub const BLINK_PERIOD: f64 = 500.0;

/// One 500 ms visibility clock: visible first, then toggling.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BlinkClock {
    elapsed: f64,
}

impl BlinkClock {
    /// Advances by a delta in milliseconds.
    pub fn advance(&mut self, delta: f64) {
        self.elapsed += delta;
    }

    /// Restarts the cycle, visible.
    pub fn reset(&mut self) {
        self.elapsed = 0.0;
    }

    /// Milliseconds since the start.
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// Whether the widget is visible now.
    pub fn visible(&self) -> bool {
        ((self.elapsed / BLINK_PERIOD).floor() as i64).rem_euclid(2) == 0
    }
}

#[cfg(test)]
#[path = "../../tests/unit/ui.rs"]
mod tests;
