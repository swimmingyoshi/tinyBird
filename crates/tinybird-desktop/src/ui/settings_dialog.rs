//! The Settings dialog.
//!
//! A tab is a list of [`Row`]s that the app builds from its live state each
//! frame, so the dialog never holds a copy of a setting that could drift from
//! the real one. This module only lays rows out, draws them, hit-tests them and
//! turns keys into [`Edit`]s; applying an edit is the app's job, through the
//! same commands the menu bar uses.
//!
//! Changes apply as they are made, the way the menus already behave, so there
//! is no OK/Cancel: what you see behind the dialog is what you get.

use super::canvas::{text_width, Align, Rect};
use super::input::UiKey;
use super::widget::{self, Ui, CONTROL_PAD_X, TEXT_SCALE};

/// Tab names, in order.
pub const TABS: [&str; 6] = [
    "General",
    "Video",
    "Audio",
    "Dashboard",
    "Controls",
    "Paths",
];

/// The index of the Controls tab.
pub const CONTROLS_TAB: usize = 4;

/// The index of the Paths tab.
pub const PATHS_TAB: usize = 5;

/// The most rows any tab has. The dialog is sized for this so it does not
/// change height when switching tabs. Controls has the most: eleven actions
/// and a reset button.
pub const MAX_ROWS: usize = 12;

const ROW_H: i32 = 22;
const TITLE_H: i32 = 30;
const TAB_H: i32 = 20;
const FOOTER_H: i32 = 32;
const PAD: i32 = 12;
const LABEL_W: i32 = 208;
const MAX_W: i32 = 560;
const STEP_W: i32 = 18;

/// Every setting the dialog can change. The app maps each one onto state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingId {
    MenuBar,
    StatusBar,
    ConfirmOverwrite,
    PauseOnFocusLoss,
    RecentLimit,
    WindowScale,
    Fullscreen,
    IntegerScaling,
    ColorCorrection,
    Hud,
    Volume,
    Mute,
    Theme,
    Layout,
    GameSize,
    SidePanel,
    StartExpanded,
    ExportSnapshot,
    Wallpaper,
    /// The binding for `controls::ACTIONS[n]`.
    Binding(u8),
    ResetControls,
    BiosFile,
    RomDir,
    SaveDir,
    StateDir,
    ScreenshotDir,
}

/// What a row shows and how it can be changed.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Toggle(bool),
    Choice {
        options: Vec<String>,
        selected: usize,
    },
    /// 0.0..=1.0, with the text drawn beside it (such as "80%").
    Slider {
        value: f32,
        text: String,
    },
    Button(String),
    /// Read-only text, skipped by keyboard focus.
    Info(String),
    /// The keys and pad buttons bound to an action. Pressing the row waits
    /// for a new one; `listening` is that wait.
    Binding {
        text: String,
        listening: bool,
    },
    /// A file or folder. Pressing the row picks another; `chosen` is false
    /// while the default is in use, and the text then says what that is.
    Path {
        text: String,
        chosen: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: Option<SettingId>,
    pub label: String,
    /// A keyboard shortcut for the same setting, drawn dim beside the label.
    pub shortcut: Option<&'static str>,
    pub kind: RowKind,
}

impl Row {
    pub fn new(id: SettingId, label: &str, kind: RowKind) -> Self {
        Self {
            id: Some(id),
            label: label.to_string(),
            shortcut: None,
            kind,
        }
    }

    pub fn info(label: &str, text: impl Into<String>) -> Self {
        Self {
            id: None,
            label: label.to_string(),
            shortcut: None,
            kind: RowKind::Info(text.into()),
        }
    }

    pub fn shortcut(mut self, keys: &'static str) -> Self {
        self.shortcut = Some(keys);
        self
    }

    /// Show the shortcut only when it works: see `MenuEntry::shortcut_when`.
    pub fn shortcut_when(self, works: bool, keys: &'static str) -> Self {
        if works {
            self.shortcut(keys)
        } else {
            self
        }
    }

    fn focusable(&self) -> bool {
        self.id.is_some() && !matches!(self.kind, RowKind::Info(_))
    }
}

/// A change the user asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Toggle(SettingId),
    Choose(SettingId, usize),
    Slide(SettingId, f32),
    Press(SettingId),
    /// Delete or Backspace on a binding row.
    Clear(SettingId),
}

/// What the dialog wants the app to do after a frame or a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Edit(Edit),
    Close,
}

/// Which tab is showing and which row has keyboard focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DialogState {
    pub tab: usize,
    pub focus: Option<usize>,
}

impl DialogState {
    /// Show `tab`, focusing its first row that can take focus.
    pub fn select_tab(&mut self, tab: usize, rows: &[Row]) {
        self.tab = tab % TABS.len();
        self.focus = rows.iter().position(Row::focusable);
    }
}

/// Where everything goes, for a window of the given size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub dialog: Rect,
    pub title: Rect,
    pub tabs: Rect,
    pub rows: Rect,
    pub hint: Rect,
    pub close: Rect,
}

pub fn layout(window: Rect) -> Layout {
    let w = MAX_W.min(window.w - 16).max(0);
    let h = TITLE_H + TAB_H + PAD + ROW_H * MAX_ROWS as i32 + PAD + FOOTER_H;
    let h = h.min(window.h - 8).max(0);
    let dialog = Rect::new(
        window.x + (window.w - w) / 2,
        window.y + (window.h - h) / 2,
        w,
        h,
    );
    let inner = dialog.inset_xy(PAD, 0);
    let title = Rect::new(inner.x, dialog.y, inner.w, TITLE_H);
    let tabs = Rect::new(inner.x, title.bottom(), inner.w, TAB_H);
    let footer = Rect::new(inner.x, dialog.bottom() - FOOTER_H, inner.w, FOOTER_H);
    let rows = Rect::from_corners(inner.x, tabs.bottom() + PAD, inner.right(), footer.y - 4);
    let close_w = text_width("Close", TEXT_SCALE) + CONTROL_PAD_X * 4;
    let close = Rect::new(
        footer.right() - close_w,
        footer.y + 6,
        close_w,
        FOOTER_H - 12,
    );
    let hint = Rect::from_corners(footer.x, footer.y, close.x - 8, footer.bottom());
    Layout {
        dialog,
        title,
        tabs,
        rows,
        hint,
        close,
    }
}

/// The rectangle of row `index`.
pub fn row_rect(layout: &Layout, index: usize) -> Rect {
    Rect::new(
        layout.rows.x,
        layout.rows.y + index as i32 * ROW_H,
        layout.rows.w,
        ROW_H,
    )
}

/// The part of a row to the right of its label, where the control sits.
pub fn control_rect(row: Rect) -> Rect {
    let x = row.x + LABEL_W.min(row.w / 2);
    Rect::new(x, row.y + 3, (row.right() - x).max(0), row.h - 6)
}

/// Whether a choice's options fit side by side, or need a `< value >` stepper.
pub fn choice_fits(control: Rect, options: &[String]) -> bool {
    if options.is_empty() {
        return false;
    }
    let widest = options
        .iter()
        .map(|o| text_width(o, TEXT_SCALE))
        .max()
        .unwrap_or(0);
    let each = (control.w - 2 * (options.len() as i32 - 1)) / options.len() as i32;
    each >= widest + 6
}

/// Draw the dialog over whatever is already in the buffer.
/// `hint` is the line at the bottom left, which says how this tab works.
pub fn draw(
    ui: &mut Ui<'_, '_>,
    state: &mut DialogState,
    rows: &[Row],
    hint: &str,
) -> Option<Outcome> {
    let window = ui.canvas.bounds();
    let layout = layout(window);
    if layout.dialog.is_empty() {
        return None;
    }

    ui.canvas.dim_rect(window, 160);
    ui.canvas.fill_rect(layout.dialog, ui.palette.surface);
    ui.canvas.stroke_rect(layout.dialog, 1, ui.palette.border);
    ui.canvas.fill_rect(
        Rect::new(layout.dialog.x, layout.dialog.y, layout.dialog.w, 2),
        ui.palette.accent,
    );
    ui.canvas.text_in(
        layout.title,
        Align::Left,
        "SETTINGS",
        TEXT_SCALE,
        ui.palette.accent,
    );
    ui.canvas.text_in(
        layout.title,
        Align::Right,
        "Ctrl+,",
        TEXT_SCALE,
        ui.palette.ink_muted,
    );

    let mut outcome = None;
    if let Some(tab) = widget::tab_strip(ui, layout.tabs, &TABS, state.tab) {
        // The rows belong to the old tab; the app rebuilds them next frame,
        // and focus is placed then by `settle_focus`.
        state.tab = tab;
        state.focus = None;
        return None;
    }

    for (index, row) in rows.iter().enumerate().take(MAX_ROWS) {
        let rect = row_rect(&layout, index);
        if let Some(edit) = draw_row(ui, rect, row, state.focus == Some(index)) {
            state.focus = Some(index);
            outcome = Some(Outcome::Edit(edit));
        }
    }

    ui.canvas.text_in(
        layout.hint,
        Align::Left,
        hint,
        TEXT_SCALE,
        ui.palette.ink_muted,
    );
    if widget::button_styled(ui, layout.close, "Close", true, true) {
        outcome = Some(Outcome::Close);
    }
    outcome
}

fn draw_row(ui: &mut Ui<'_, '_>, rect: Rect, row: &Row, focused: bool) -> Option<Edit> {
    let enabled = row.id.is_some();
    if focused {
        ui.canvas.fill_rect(rect, ui.palette.selection);
        ui.canvas
            .fill_rect(Rect::new(rect.x, rect.y, 2, rect.h), ui.palette.accent);
    }
    let control = control_rect(rect);
    let label = Rect::from_corners(rect.x + 8, rect.y, control.x - 8, rect.bottom());
    ui.canvas.text_in(
        label,
        Align::Left,
        &row.label,
        TEXT_SCALE,
        if matches!(row.kind, RowKind::Info(_)) {
            ui.palette.ink_muted
        } else {
            ui.palette.ink
        },
    );
    if let Some(keys) = row.shortcut {
        ui.canvas
            .text_in(label, Align::Right, keys, TEXT_SCALE, ui.palette.ink_muted);
    }

    if let RowKind::Info(text) = &row.kind {
        ui.canvas
            .text_in(control, Align::Left, text, TEXT_SCALE, ui.palette.ink);
        return None;
    }
    let id = row.id?;
    match &row.kind {
        RowKind::Toggle(on) => {
            let clicked = enabled && ui.input.clicked(rect);
            widget::checkbox(ui, control, if *on { "On" } else { "Off" }, *on, enabled);
            clicked.then_some(Edit::Toggle(id))
        }
        RowKind::Choice { options, selected } => {
            if choice_fits(control, options) {
                let labels: Vec<&str> = options.iter().map(String::as_str).collect();
                widget::radio_row(ui, control, &labels, *selected, enabled)
                    .filter(|chosen| chosen != selected)
                    .map(|chosen| Edit::Choose(id, chosen))
            } else {
                stepper(ui, control, options, *selected).map(|chosen| Edit::Choose(id, chosen))
            }
        }
        RowKind::Slider { value, text } => {
            let text_w = text_width("100%", TEXT_SCALE) + 8;
            let track = Rect::new(control.x, control.y, (control.w - text_w).max(0), control.h);
            ui.canvas.text_in(
                Rect::new(track.right() + 8, control.y, text_w, control.h),
                Align::Left,
                text,
                TEXT_SCALE,
                ui.palette.ink,
            );
            widget::slider(ui, track, *value, enabled).map(|value| Edit::Slide(id, value))
        }
        RowKind::Button(text) => {
            let w = (text_width(text, TEXT_SCALE) + CONTROL_PAD_X * 2).min(control.w);
            let button = Rect::new(control.x, control.y, w, control.h);
            widget::button(ui, button, text, enabled).then_some(Edit::Press(id))
        }
        RowKind::Binding { text, listening } => {
            let (shown, colour) = if *listening {
                ("Press a key or pad button...", ui.palette.accent)
            } else if text.is_empty() {
                ("Not set", ui.palette.danger)
            } else {
                (text.as_str(), ui.palette.ink)
            };
            ui.canvas
                .text_in(control, Align::Left, shown, TEXT_SCALE, colour);
            ui.input.clicked(rect).then_some(Edit::Press(id))
        }
        RowKind::Path { text, chosen } => {
            let change_w = text_width("Change...", TEXT_SCALE) + CONTROL_PAD_X * 2;
            let button = Rect::new(control.right() - change_w, control.y, change_w, control.h);
            let shown = Rect::from_corners(control.x, control.y, button.x - 6, control.bottom());
            let colour = if *chosen {
                ui.palette.ink
            } else {
                ui.palette.ink_muted
            };
            let text = fit_from_the_end(text, shown.w);
            ui.canvas
                .text_in(shown, Align::Left, &text, TEXT_SCALE, colour);
            let pressed = widget::button(ui, button, "Change...", enabled);
            (pressed || ui.input.clicked(shown)).then_some(Edit::Press(id))
        }
        RowKind::Info(_) => None,
    }
}

/// `text` cut to `width` pixels by dropping its start: the end of a path is
/// the part that names the file or folder.
fn fit_from_the_end(text: &str, width: i32) -> String {
    if text_width(text, TEXT_SCALE) <= width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    (1..chars.len())
        .map(|skip| format!("...{}", chars[skip..].iter().collect::<String>()))
        .find(|cut| text_width(cut, TEXT_SCALE) <= width)
        .unwrap_or_default()
}

/// `< value >`: the arrows step back and forward, the middle steps forward.
fn stepper(ui: &mut Ui<'_, '_>, rect: Rect, options: &[String], selected: usize) -> Option<usize> {
    let count = options.len();
    if count == 0 {
        return None;
    }
    let back = Rect::new(rect.x, rect.y, STEP_W, rect.h);
    let forward = Rect::new(rect.right() - STEP_W, rect.y, STEP_W, rect.h);
    let middle = Rect::from_corners(back.right() + 2, rect.y, forward.x - 2, rect.bottom());
    let stepped_back = widget::button(ui, back, "<", true);
    let stepped_forward = widget::button(ui, forward, ">", true);
    ui.canvas.fill_rect(middle, ui.palette.surface_sunken);
    ui.canvas.stroke_rect(middle, 1, ui.palette.chrome_border);
    ui.canvas.text_in(
        middle,
        Align::Center,
        &options[selected % count],
        TEXT_SCALE,
        ui.palette.ink,
    );
    if stepped_back {
        Some((selected + count - 1) % count)
    } else if stepped_forward || ui.input.clicked(middle) {
        Some((selected + 1) % count)
    } else {
        None
    }
}

/// Put focus on a row that can take it, after the rows changed under it.
pub fn settle_focus(state: &mut DialogState, rows: &[Row]) {
    let valid = state
        .focus
        .is_some_and(|index| rows.get(index).is_some_and(Row::focusable));
    if !valid {
        state.focus = rows.iter().position(Row::focusable);
    }
}

/// Handle a key while the dialog is open. Every key is the dialog's: it is
/// modal, so nothing reaches the game or the menus behind it.
pub fn handle_key(state: &mut DialogState, rows: &[Row], key: UiKey) -> Option<Outcome> {
    let next_focus = |from: Option<usize>, step: isize| -> Option<usize> {
        let focusable: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.focusable())
            .map(|(index, _)| index)
            .collect();
        if focusable.is_empty() {
            return None;
        }
        let at = from
            .and_then(|f| focusable.iter().position(|&i| i == f))
            .map(|p| p as isize)
            .unwrap_or(if step > 0 { -1 } else { 0 });
        let len = focusable.len() as isize;
        Some(focusable[(at + step).rem_euclid(len) as usize])
    };

    match key {
        UiKey::Escape => return Some(Outcome::Close),
        UiKey::Tab | UiKey::PageDown => {
            state.tab = (state.tab + 1) % TABS.len();
            state.focus = None;
        }
        UiKey::PageUp => {
            state.tab = (state.tab + TABS.len() - 1) % TABS.len();
            state.focus = None;
        }
        UiKey::Up => state.focus = next_focus(state.focus, -1),
        UiKey::Down => state.focus = next_focus(state.focus, 1),
        UiKey::Home => state.focus = next_focus(None, 1),
        UiKey::End => state.focus = next_focus(None, -1),
        UiKey::Left | UiKey::Right | UiKey::Enter | UiKey::Space => {
            let row = state.focus.and_then(|index| rows.get(index))?;
            let id = row.id?;
            let forward = key != UiKey::Left;
            let edit = match (&row.kind, key) {
                (RowKind::Toggle(_), UiKey::Enter | UiKey::Space) => Edit::Toggle(id),
                (
                    RowKind::Button(_) | RowKind::Binding { .. } | RowKind::Path { .. },
                    UiKey::Enter | UiKey::Space,
                ) => Edit::Press(id),
                (RowKind::Choice { options, selected }, _) if !options.is_empty() => {
                    let count = options.len();
                    let next = if forward {
                        (selected + 1) % count
                    } else {
                        (selected + count - 1) % count
                    };
                    Edit::Choose(id, next)
                }
                (RowKind::Slider { value, .. }, UiKey::Left | UiKey::Right) => {
                    let step = if forward { 0.05 } else { -0.05 };
                    Edit::Slide(id, (value + step).clamp(0.0, 1.0))
                }
                _ => return None,
            };
            return Some(Outcome::Edit(edit));
        }
        UiKey::Delete | UiKey::Backspace => {
            let row = state.focus.and_then(|index| rows.get(index))?;
            if let (Some(id), RowKind::Binding { .. } | RowKind::Path { .. }) = (row.id, &row.kind)
            {
                return Some(Outcome::Edit(Edit::Clear(id)));
            }
        }
        _ => {}
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::canvas::Canvas;
    use crate::ui::input::{MouseButton, UiInput};
    use crate::ui::theme;

    fn rows() -> Vec<Row> {
        vec![
            Row::info("Settings file", "settings.json"),
            Row::new(SettingId::StatusBar, "Status bar", RowKind::Toggle(true)),
            Row::new(
                SettingId::WindowScale,
                "Window scale",
                RowKind::Choice {
                    options: vec!["1x".into(), "2x".into(), "3x".into()],
                    selected: 1,
                },
            ),
            Row::new(
                SettingId::Volume,
                "Volume",
                RowKind::Slider {
                    value: 0.5,
                    text: "50%".into(),
                },
            ),
        ]
    }

    const WINDOW: Rect = Rect::new(0, 0, 736, 520);

    #[test]
    fn the_dialog_fits_the_window_and_every_row_fits_the_dialog() {
        let layout = layout(WINDOW);
        assert!(layout.dialog.x >= 0 && layout.dialog.right() <= WINDOW.w);
        assert!(layout.dialog.y >= 0 && layout.dialog.bottom() <= WINDOW.h);
        let last = row_rect(&layout, MAX_ROWS - 1);
        assert!(last.bottom() <= layout.rows.bottom() + 4, "rows overflow");
        assert!(layout.close.bottom() <= layout.dialog.bottom());
        assert!(layout.hint.right() < layout.close.x);
    }

    #[test]
    fn short_choices_sit_side_by_side_and_long_ones_step() {
        let control = control_rect(row_rect(&layout(WINDOW), 0));
        let short: Vec<String> = ["1x", "2x", "3x", "4x"].map(String::from).to_vec();
        let long: Vec<String> = ["Classic", "Left Info", "Split Sidebars", "Cozy Game"]
            .map(String::from)
            .to_vec();
        assert!(choice_fits(control, &short));
        assert!(!choice_fits(control, &long));
    }

    #[test]
    fn focus_skips_read_only_rows_and_wraps() {
        let rows = rows();
        let mut state = DialogState::default();
        state.select_tab(0, &rows);
        assert_eq!(state.focus, Some(1), "the info row cannot take focus");
        handle_key(&mut state, &rows, UiKey::Up);
        assert_eq!(
            state.focus,
            Some(3),
            "up from the first row wraps to the last"
        );
        handle_key(&mut state, &rows, UiKey::Down);
        assert_eq!(state.focus, Some(1));
    }

    #[test]
    fn keys_turn_into_edits_for_the_focused_row() {
        let rows = rows();
        let mut state = DialogState {
            tab: 0,
            focus: Some(1),
        };
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Space),
            Some(Outcome::Edit(Edit::Toggle(SettingId::StatusBar)))
        );
        state.focus = Some(2);
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Left),
            Some(Outcome::Edit(Edit::Choose(SettingId::WindowScale, 0)))
        );
        state.focus = Some(3);
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Right),
            Some(Outcome::Edit(Edit::Slide(SettingId::Volume, 0.55)))
        );
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Escape),
            Some(Outcome::Close)
        );
    }

    #[test]
    fn tab_moves_to_the_next_tab_and_wraps() {
        let mut state = DialogState {
            tab: TABS.len() - 1,
            focus: Some(1),
        };
        handle_key(&mut state, &rows(), UiKey::Tab);
        assert_eq!(state.tab, 0);
        assert_eq!(state.focus, None, "focus is placed again for the new tab");
    }

    /// Click the middle of `rect` in a real draw pass.
    fn click(rows: &[Row], state: &mut DialogState, at: Rect) -> Option<Outcome> {
        let mut buffer = vec![0u32; (WINDOW.w * WINDOW.h) as usize];
        let mut canvas = Canvas::new(&mut buffer, WINDOW.w as usize, WINDOW.h as usize);
        let mut input = UiInput::new();
        input.set_pointer(at.center_x(), at.center_y());
        input.set_button(MouseButton::Left, true);
        input.set_button(MouseButton::Left, false);
        let palette = theme::palette(0);
        let mut ui = Ui::new(&mut canvas, &input, palette);
        draw(&mut ui, state, rows, "hint")
    }

    #[test]
    fn clicking_a_toggle_row_anywhere_toggles_it_and_takes_focus() {
        let rows = rows();
        let mut state = DialogState::default();
        let row = row_rect(&layout(WINDOW), 1);
        let label_side = Rect::new(row.x + 4, row.y, 20, row.h);
        assert_eq!(
            click(&rows, &mut state, label_side),
            Some(Outcome::Edit(Edit::Toggle(SettingId::StatusBar)))
        );
        assert_eq!(state.focus, Some(1));
    }

    fn binding_rows() -> Vec<Row> {
        vec![
            Row::new(
                SettingId::Binding(0),
                "Up",
                RowKind::Binding {
                    text: "Up  /  D-pad up".into(),
                    listening: false,
                },
            ),
            Row::new(
                SettingId::ResetControls,
                "Reset",
                RowKind::Button("Reset to defaults".into()),
            ),
        ]
    }

    #[test]
    fn a_binding_row_waits_on_enter_and_clears_on_delete() {
        let rows = binding_rows();
        let mut state = DialogState {
            tab: CONTROLS_TAB,
            focus: Some(0),
        };
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Enter),
            Some(Outcome::Edit(Edit::Press(SettingId::Binding(0))))
        );
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Delete),
            Some(Outcome::Edit(Edit::Clear(SettingId::Binding(0))))
        );
        state.focus = Some(1);
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Backspace),
            None,
            "a button row has nothing to clear"
        );
    }

    #[test]
    fn a_path_row_picks_on_enter_or_click_and_resets_on_delete() {
        let rows = vec![Row::new(
            SettingId::SaveDir,
            "Saves",
            RowKind::Path {
                text: "Beside each ROM".into(),
                chosen: false,
            },
        )];
        let mut state = DialogState {
            tab: PATHS_TAB,
            focus: Some(0),
        };
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Enter),
            Some(Outcome::Edit(Edit::Press(SettingId::SaveDir)))
        );
        assert_eq!(
            handle_key(&mut state, &rows, UiKey::Delete),
            Some(Outcome::Edit(Edit::Clear(SettingId::SaveDir)))
        );
        let control = control_rect(row_rect(&layout(WINDOW), 0));
        let change = Rect::new(control.right() - 10, control.y, 10, control.h);
        assert_eq!(
            click(&rows, &mut DialogState::default(), change),
            Some(Outcome::Edit(Edit::Press(SettingId::SaveDir)))
        );
    }

    #[test]
    fn long_paths_lose_their_start_to_fit() {
        let path = "C:/Users/someone/Documents/Games/GBA/saves";
        let width = text_width("...Games/GBA/saves", TEXT_SCALE);
        let cut = fit_from_the_end(path, width);
        assert!(text_width(&cut, TEXT_SCALE) <= width);
        assert!(cut.starts_with("...") && cut.ends_with("saves"), "{cut}");
        assert_eq!(fit_from_the_end("short", 500), "short");
    }

    #[test]
    fn clicking_a_binding_row_presses_it() {
        let rows = binding_rows();
        let mut state = DialogState::default();
        assert_eq!(
            click(&rows, &mut state, row_rect(&layout(WINDOW), 0)),
            Some(Outcome::Edit(Edit::Press(SettingId::Binding(0))))
        );
    }

    #[test]
    fn clicking_close_closes() {
        let rows = rows();
        let mut state = DialogState::default();
        assert_eq!(
            click(&rows, &mut state, layout(WINDOW).close),
            Some(Outcome::Close)
        );
    }

    #[test]
    fn clicking_a_choice_picks_that_option() {
        let rows = rows();
        let mut state = DialogState::default();
        let control = control_rect(row_rect(&layout(WINDOW), 2));
        let third = widget::segment_rects(control, 3, 2)[2];
        assert_eq!(
            click(&rows, &mut state, third),
            Some(Outcome::Edit(Edit::Choose(SettingId::WindowScale, 2)))
        );
    }
}
