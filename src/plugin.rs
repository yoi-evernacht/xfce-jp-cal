// Plugin core: panel label, timer, calendar toggle, and settings dialog.

use std::cell::RefCell;
use std::rc::Rc;

use chrono::Local;
use glib::prelude::*;
use glib::translate::from_glib_borrow;
use gtk::prelude::*;

use crate::{calendar::CalendarPopup, ffi, settings};

// ── Plugin state ─────────────────────────────────────────────────────────────

struct State {
    plugin: *mut ffi::XfcePanelPlugin,
    label: gtk::Label,
    config: settings::Config,
    calendar: Option<gtk::Window>,
    /// Set to `false` when the plugin widget is destroyed; prevents FFI calls
    /// on a freed GObject and stops the 1-second timer.
    alive: bool,
}

// SAFETY: State contains a raw pointer (*mut XfcePanelPlugin) which is !Send.
// This impl is sound because:
//   1. State is only ever created and accessed on the GTK main thread.
//   2. The Rc<RefCell<State>> wrapper is never moved across threads.
//   3. All closures capturing State are registered via glib::timeout_add_seconds_local
//      and connect_local, which guarantee main-thread execution.
// If async runtimes (tokio::spawn, etc.) are introduced, this must be revisited.
unsafe impl Send for State {}

impl State {
    /// Format the current time and update the panel label.
    fn update_label(&self) {
        let now = Local::now();
        let fmt = self.config.format.replace("\\n", "\n");

        // Guard against invalid format strings (e.g. a lone `%`).
        let text = std::panic::catch_unwind(|| now.format(&fmt).to_string())
            .unwrap_or_else(|_| "?".into());

        let num_lines = text.lines().count();
        let has_font = !self.config.font.is_empty();

        self.label.set_justify(gtk::Justification::Center);

        if !has_font && num_lines <= 1 {
            // Single line, no custom font → let the panel theme decide.
            self.label.set_text(&text);
            return;
        }

        let escaped = text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");

        let markup = if num_lines <= 1 {
            // Custom font, single line.
            let font = escape_xml_attr(&self.config.font);
            format!("<span font=\"{font}\">{escaped}</span>")
        } else {
            // Multi-line → calculate font size to fit panel height.
            let panel_px = unsafe { ffi::xfce_panel_plugin_get_size(self.plugin) } as f64;
            let font_pt = (panel_px * 72.0 / (96.0 * 1.55 * num_lines as f64)).clamp(5.0, 32.0);
            let pango_size = (font_pt * pango::SCALE as f64) as i32;

            let mut desc = if has_font {
                pango::FontDescription::from_string(&self.config.font)
            } else {
                pango::FontDescription::new()
            };
            desc.set_size(pango_size);
            let font = escape_xml_attr(&desc.to_str());
            format!("<span font=\"{font}\">{escaped}</span>")
        };

        self.label.set_markup(&markup);
    }
}

/// Escape a string for use in an XML/Pango markup attribute value.
fn escape_xml_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// ── Calendar lifecycle ───────────────────────────────────────────────────────
//
// All calendar close paths (click toggle, Escape key, plugin destroy) funnel
// through the window's "destroy" signal handler, which is the single point
// that calls unblock_menu and resets State.calendar.  This prevents the
// double-unblock / double-destroy bug that occurred when connect_escape
// operated independently from State.

/// Toggle the calendar popup (open if closed, close if open).
fn toggle_calendar(state: &Rc<RefCell<State>>) {
    let has_calendar = state.borrow().calendar.is_some();
    if has_calendar {
        // Take the window out of state, then destroy it.
        // The destroy handler (connected below) calls unblock_menu.
        let win = state.borrow_mut().calendar.take();
        if let Some(win) = win {
            unsafe { win.destroy(); }
        }
    } else {
        let (plugin, cal_font, week_start) = {
            let s = state.borrow();
            (s.plugin, s.config.calendar_font.clone(), s.config.week_start)
        };
        let win = unsafe {
            CalendarPopup::new(plugin)
                .font(&cal_font)
                .week_start(week_start)
                .show()
        };

        // Centralized cleanup: unblock_menu and reset state on any close path
        // (Escape key, explicit toggle, plugin removal, etc.).
        let state_weak = Rc::downgrade(state);
        win.connect_destroy(move |_| {
            if let Some(st) = state_weak.upgrade() {
                if let Ok(mut s) = st.try_borrow_mut() {
                    s.calendar = None;
                    if s.alive {
                        unsafe { ffi::xfce_panel_plugin_unblock_menu(s.plugin); }
                    }
                }
            }
        });

        state.borrow_mut().calendar = Some(win);
    }
}

/// Close the calendar popup if it is currently open.
fn close_calendar(state: &Rc<RefCell<State>>) {
    let win = state.borrow_mut().calendar.take();
    if let Some(win) = win {
        unsafe { win.destroy(); }
    }
}

// ── Setup ────────────────────────────────────────────────────────────────────

/// Initialise the plugin: create widgets, connect signals.
///
/// # Safety
/// `plugin` must be a valid XfcePanelPlugin pointer.
pub unsafe fn setup(plugin: *mut ffi::XfcePanelPlugin) {
    let config = settings::load(plugin);

    // Borrow the plugin widget without touching its refcount.
    // from_glib_none would ref-sink then unref on drop → widget destroyed.
    let plugin_widget = from_glib_borrow::<_, gtk::Widget>(ffi::plugin_as_widget(plugin));

    let event_box = gtk::EventBox::new();
    let label = gtk::Label::new(None);
    event_box.add(&label);

    let Some(container) = plugin_widget.downcast_ref::<gtk::Container>() else {
        eprintln!("xfce-jp-cal: plugin is not a GtkContainer");
        return;
    };
    container.add(&event_box);

    ffi::xfce_panel_plugin_add_action_widget(plugin, event_box.as_ptr() as *mut _);
    ffi::xfce_panel_plugin_menu_show_configure(plugin);

    let state = Rc::new(RefCell::new(State {
        plugin,
        label,
        config,
        calendar: None,
        alive: true,
    }));

    state.borrow().update_label();
    event_box.show_all();

    // Tick every second. Stops automatically when alive becomes false.
    {
        let state = Rc::clone(&state);
        glib::timeout_add_seconds_local(1, move || {
            let s = state.borrow();
            if !s.alive {
                return glib::ControlFlow::Break;
            }
            s.update_label();
            glib::ControlFlow::Continue
        });
    }

    // Re-render when the panel size changes.
    {
        let state = Rc::clone(&state);
        plugin_widget.connect_local("size-changed", false, move |_| {
            let s = state.borrow();
            if s.alive {
                s.update_label();
            }
            Some(true.to_value())
        });
    }

    // Left-click → toggle calendar popup.
    {
        let state = Rc::clone(&state);
        event_box.connect_button_press_event(move |_, event| {
            if event.button() == 1 {
                toggle_calendar(&state);
            }
            glib::Propagation::Proceed
        });
    }

    // Right-click "Configure" → settings dialog.
    {
        let state = Rc::clone(&state);
        plugin_widget.connect_local("configure-plugin", false, move |_| {
            close_calendar(&state);

            let plugin = state.borrow().plugin;
            let current = state.borrow().config.clone();
            if let Some(new_cfg) = settings::show_dialog(plugin, gtk::Window::NONE, &current) {
                let mut s = state.borrow_mut();
                s.config = new_cfg;
                s.update_label();
            }
            None
        });
    }

    // Clean up when the plugin is removed from the panel.
    // Marks state dead (stops the timer and prevents further FFI calls)
    // and destroys any open calendar window.
    {
        let state = Rc::clone(&state);
        plugin_widget.connect_local("destroy", false, move |_| {
            let mut s = state.borrow_mut();
            s.alive = false;
            let win = s.calendar.take();
            drop(s);
            // The calendar's destroy handler checks s.alive and skips
            // unblock_menu since the plugin is being torn down.
            if let Some(win) = win {
                unsafe { win.destroy(); }
            }
            None
        });
    }
    // plugin_widget (Borrowed) drops here — no unref, floating ref intact.
}
