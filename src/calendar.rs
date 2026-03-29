// Calendar popup window with Japanese holiday support.
//
// Uses the builder pattern for construction:
//
//   let win = unsafe {
//       CalendarPopup::new(plugin)
//           .font("Noto Sans CJK JP 11")
//           .week_start(0)
//           .show()
//   };

use std::cell::RefCell;
use std::os::raw::c_int;
use std::rc::Rc;
use std::sync::OnceLock;

use cairo::Context;
use chrono::{Datelike, Local, NaiveDate};
use gdk::EventMask;
use glib::prelude::*;
use gtk::prelude::*;
use gtk::{DrawingArea, Orientation};

use crate::{ffi, holidays};

// ── Dark theme palette ───────────────────────────────────────────────────────

const BG:       (f64, f64, f64) = (0.15, 0.15, 0.18);
const HEADER:   (f64, f64, f64) = (0.10, 0.10, 0.12);
const FG:       (f64, f64, f64) = (0.88, 0.88, 0.90);
const SAT:      (f64, f64, f64) = (0.45, 0.70, 1.00);
const SUN_HOL:  (f64, f64, f64) = (1.00, 0.42, 0.42);
const TODAY_BG: (f64, f64, f64) = (0.22, 0.30, 0.45);
const TODAY_BD: (f64, f64, f64) = (0.40, 0.65, 1.00);

// ── Grid geometry ────────────────────────────────────────────────────────────

const CELL_W: f64 = 36.0;
const CELL_H: f64 = 28.0;
const HEADER_H: f64 = 24.0;
const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];

// ── CalendarPopup builder ────────────────────────────────────────────────────

/// Builder for the calendar popup window.
pub struct CalendarPopup {
    plugin: *mut ffi::XfcePanelPlugin,
    font: String,
    week_start: usize,
}

impl CalendarPopup {
    /// Create a new builder bound to the given panel plugin.
    pub fn new(plugin: *mut ffi::XfcePanelPlugin) -> Self {
        Self {
            plugin,
            font: String::new(),
            week_start: 0,
        }
    }

    /// Set the Pango font description for calendar text (empty = default).
    pub fn font(mut self, desc: &str) -> Self {
        self.font = desc.to_owned();
        self
    }

    /// Set the first day of the week (0=Mon … 6=Sun).
    pub fn week_start(mut self, day: usize) -> Self {
        self.week_start = day;
        self
    }

    /// Build, display and return the calendar popup window.
    ///
    /// # Safety
    /// `self.plugin` must be a valid XfcePanelPlugin pointer.
    pub unsafe fn show(self) -> gtk::Window {
        let plugin = self.plugin;
        let today = Local::now().date_naive();
        let state = Rc::new(RefCell::new(CalState::new(today, &self.font, self.week_start)));

        let window = build_window();
        apply_dark_css(&window);

        let vbox = gtk::Box::new(Orientation::Vertical, 0);
        window.add(&vbox);

        let drawing = build_drawing_area();
        build_navigation(&vbox, &drawing, &state);
        vbox.pack_start(&drawing, true, true, 0);

        connect_draw(&drawing, &state);
        connect_tooltip(&drawing, &state);
        connect_escape(&window);

        window.show_all();
        position_at_plugin(plugin, &window);
        ffi::xfce_panel_plugin_block_menu(plugin);
        window.present();
        window
    }
}

// ── Window construction helpers ──────────────────────────────────────────────

fn build_window() -> gtk::Window {
    let w = gtk::Window::new(gtk::WindowType::Toplevel);
    w.set_type_hint(gdk::WindowTypeHint::PopupMenu);
    w.set_decorated(false);
    w.set_resizable(false);
    w.set_skip_taskbar_hint(true);
    w.set_skip_pager_hint(true);
    w.set_keep_above(true);
    w.add_events(EventMask::FOCUS_CHANGE_MASK);
    w
}

fn apply_dark_css(window: &gtk::Window) {
    static CSS_REGISTERED: OnceLock<()> = OnceLock::new();
    CSS_REGISTERED.get_or_init(|| {
        let css = gtk::CssProvider::new();
        let _ = css.load_from_data(
            b".jp-cal-popup, .jp-cal-popup box, .jp-cal-popup button, .jp-cal-popup label {
                background-color: #26262e; color: #e0e0e6; border: none;
              }
              .jp-cal-popup button {
                padding: 2px 8px; border-radius: 4px; background-color: #35353f; min-height: 0;
              }
              .jp-cal-popup button:hover { background-color: #4a4a58; }",
        );
        if let Some(screen) = gdk::Screen::default() {
            gtk::StyleContext::add_provider_for_screen(
                &screen,
                &css,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });
    window.style_context().add_class("jp-cal-popup");
}

fn build_drawing_area() -> DrawingArea {
    let drawing = DrawingArea::new();
    let canvas_w = CELL_W * 7.0;
    let canvas_h = CELL_H * 6.0 + HEADER_H;
    drawing.set_size_request(canvas_w as i32, canvas_h as i32);
    drawing
}

fn build_navigation(
    vbox: &gtk::Box,
    drawing: &DrawingArea,
    state: &Rc<RefCell<CalState>>,
) {
    let hbox = gtk::Box::new(Orientation::Horizontal, 4);
    let prev = gtk::Button::with_label("‹");
    let next = gtk::Button::with_label("›");
    let label = gtk::Label::new(None);

    hbox.pack_start(&prev, false, false, 2);
    hbox.pack_start(&label, true, true, 0);
    hbox.pack_end(&next, false, false, 2);
    vbox.pack_start(&hbox, false, false, 4);

    // Initial month label.
    {
        let s = state.borrow();
        label.set_text(&format!("{}年{}月", s.year, s.month));
    }

    // Prev month button.
    {
        let state = Rc::clone(state);
        let drawing = drawing.clone();
        let label = label.clone();
        prev.connect_clicked(move |_| {
            let mut s = state.borrow_mut();
            s.prev_month();
            label.set_text(&format!("{}年{}月", s.year, s.month));
            drawing.queue_draw();
        });
    }

    // Next month button.
    {
        let state = Rc::clone(state);
        let drawing = drawing.clone();
        let label = label;
        next.connect_clicked(move |_| {
            let mut s = state.borrow_mut();
            s.next_month();
            label.set_text(&format!("{}年{}月", s.year, s.month));
            drawing.queue_draw();
        });
    }
}

fn connect_draw(drawing: &DrawingArea, state: &Rc<RefCell<CalState>>) {
    let state = Rc::clone(state);
    drawing.connect_draw(move |_, cr| {
        draw_calendar(cr, &state.borrow());
        glib::Propagation::Proceed
    });
}

fn connect_tooltip(drawing: &DrawingArea, state: &Rc<RefCell<CalState>>) {
    drawing.set_has_tooltip(true);
    let state = Rc::clone(state);
    drawing.connect_query_tooltip(move |_, x, y, _, tooltip| {
        let s = state.borrow();
        match cell_holiday_name(&s, x as f64, y as f64) {
            Some(name) => {
                tooltip.set_text(Some(name));
                true
            }
            None => false,
        }
    });
}

fn connect_escape(window: &gtk::Window) {
    let window_weak = window.downgrade();
    window.connect_key_press_event(move |_, ev| {
        if ev.keyval() == gdk::keys::constants::Escape {
            if let Some(w) = window_weak.upgrade() {
                // The window's "destroy" signal handler (connected in plugin.rs)
                // will call unblock_menu and reset State.calendar.
                unsafe { w.destroy(); }
            }
        }
        glib::Propagation::Proceed
    });
}

unsafe fn position_at_plugin(plugin: *mut ffi::XfcePanelPlugin, window: &gtk::Window) {
    let mut x: c_int = 0;
    let mut y: c_int = 0;
    ffi::xfce_panel_plugin_position_widget(
        plugin,
        window.as_ptr() as *mut _,
        std::ptr::null_mut(),
        &mut x,
        &mut y,
    );
    window.move_(x, y);
}

// ── Calendar state ───────────────────────────────────────────────────────────

struct CalState {
    year: i32,
    month: u32,
    today: NaiveDate,
    holidays: Vec<(NaiveDate, String)>,
    cached_year: i32,
    font_family: String,
    week_start: usize,
}

impl CalState {
    fn new(today: NaiveDate, font_desc: &str, week_start: usize) -> Self {
        let year = today.year();
        let font_family = if font_desc.is_empty() {
            String::new()
        } else {
            pango::FontDescription::from_string(font_desc)
                .family()
                .map(|s| s.to_string())
                .unwrap_or_default()
        };
        CalState {
            year,
            month: today.month(),
            today,
            holidays: holidays::holidays_for_year(year),
            cached_year: year,
            font_family,
            week_start,
        }
    }

    fn ensure_cache(&mut self) {
        if self.cached_year != self.year {
            self.holidays = holidays::holidays_for_year(self.year);
            self.cached_year = self.year;
        }
    }

    fn prev_month(&mut self) {
        if self.month == 1 {
            self.year -= 1;
            self.month = 12;
        } else {
            self.month -= 1;
        }
        self.ensure_cache();
    }

    fn next_month(&mut self) {
        if self.month == 12 {
            self.year += 1;
            self.month = 1;
        } else {
            self.month += 1;
        }
        self.ensure_cache();
    }

    fn holiday_name(&self, date: NaiveDate) -> Option<&str> {
        self.holidays
            .iter()
            .find(|(d, _)| *d == date)
            .map(|(_, n)| n.as_str())
    }

    /// Column offset of the 1st day of the month within the grid.
    fn start_col(&self) -> Option<usize> {
        let first = NaiveDate::from_ymd_opt(self.year, self.month, 1)?;
        Some((first.weekday().num_days_from_monday() as usize + 7 - self.week_start) % 7)
    }

    /// Map grid column to weekday index in WEEKDAYS (0=Mon … 6=Sun).
    fn weekday_index(&self, col: usize) -> usize {
        (self.week_start + col) % 7
    }
}

// ── Tooltip helper ────────────────────────────────────────────────────────────

fn cell_holiday_name(state: &CalState, x: f64, y: f64) -> Option<&str> {
    if y < HEADER_H {
        return None;
    }
    let col = (x / CELL_W) as usize;
    let row = ((y - HEADER_H) / CELL_H) as usize;
    let cell_index = row * 7 + col;
    let start_col = state.start_col()?;

    if cell_index < start_col {
        return None;
    }
    let day = (cell_index - start_col + 1) as u32;
    if day < 1 || day > days_in_month(state.year, state.month) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(state.year, state.month, day)?;
    state.holiday_name(date)
}

// ── Cairo drawing ─────────────────────────────────────────────────────────────

fn draw_calendar(cr: &Context, state: &CalState) {
    // Background
    let (r, g, b) = BG;
    cr.set_source_rgb(r, g, b);
    let _ = cr.paint();

    // Custom font
    if !state.font_family.is_empty() {
        cr.select_font_face(
            &state.font_family,
            cairo::FontSlant::Normal,
            cairo::FontWeight::Normal,
        );
    }

    // Weekday header background
    let (r, g, b) = HEADER;
    cr.set_source_rgb(r, g, b);
    cr.rectangle(0.0, 0.0, CELL_W * 7.0, HEADER_H);
    let _ = cr.fill();

    // Weekday header labels (reordered by week_start)
    cr.set_font_size(11.0);
    for col in 0..7usize {
        let day_idx = state.weekday_index(col);
        let (r, g, b) = match day_idx {
            5 => SAT,
            6 => SUN_HOL,
            _ => FG,
        };
        cr.set_source_rgb(r, g, b);
        draw_centered_text(
            cr,
            WEEKDAYS[day_idx],
            col as f64 * CELL_W + CELL_W / 2.0,
            HEADER_H - 4.0,
        );
    }

    // Day cells
    let Some(start_col) = state.start_col() else { return };
    let dim = days_in_month(state.year, state.month);

    for day in 1..=dim {
        let cell_index = start_col + (day as usize - 1);
        let row = cell_index / 7;
        let col = cell_index % 7;
        let x = col as f64 * CELL_W;
        let y = HEADER_H + row as f64 * CELL_H;

        let Some(date) = NaiveDate::from_ymd_opt(state.year, state.month, day) else {
            continue;
        };
        let is_today = date == state.today;
        let is_holiday = state.holiday_name(date).is_some();
        let day_idx = state.weekday_index(col);
        let is_sat = day_idx == 5;
        let is_sun = day_idx == 6;

        // Today highlight
        if is_today {
            let (r, g, b) = TODAY_BG;
            cr.set_source_rgb(r, g, b);
            cr.rectangle(x + 1.0, y + 1.0, CELL_W - 2.0, CELL_H - 2.0);
            let _ = cr.fill();
            let (r, g, b) = TODAY_BD;
            cr.set_source_rgb(r, g, b);
            cr.set_line_width(1.5);
            cr.rectangle(x + 0.75, y + 0.75, CELL_W - 1.5, CELL_H - 1.5);
            let _ = cr.stroke();
        }

        // Day number
        let (r, g, b) = if is_holiday || is_sun {
            SUN_HOL
        } else if is_sat {
            SAT
        } else {
            FG
        };
        cr.set_source_rgb(r, g, b);
        cr.set_font_size(12.0);
        draw_centered_text(cr, &day.to_string(), x + CELL_W / 2.0, y + CELL_H * 0.68);

        // Holiday indicator dot
        if is_holiday {
            let (r, g, b) = SUN_HOL;
            cr.set_source_rgb(r, g, b);
            cr.arc(x + CELL_W - 5.0, y + 5.0, 2.0, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
    }
}

fn draw_centered_text(cr: &Context, text: &str, cx: f64, y: f64) {
    if let Ok(ext) = cr.text_extents(text) {
        cr.move_to(cx - ext.width() / 2.0, y);
    } else {
        cr.move_to(cx - 6.0, y);
    }
    let _ = cr.show_text(text);
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1);
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    match (first, next) {
        (Some(f), Some(n)) => (n - f).num_days() as u32,
        _ => 30, // fallback for extreme year values
    }
}
