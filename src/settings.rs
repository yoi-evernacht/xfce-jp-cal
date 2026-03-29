// Settings: load/save the plugin configuration and show the settings dialog.
//
// Config file is a simple "key=value\n" text file at the path returned by
// xfce_panel_plugin_save_location().

use std::collections::HashMap;
use std::ffi::CStr;
use std::fs;
use std::io::Write as _;
use std::path::PathBuf;

use gtk::prelude::*;
use gtk::{
    Align, Box as GtkBox, Dialog, Entry, FontButton, Label, Orientation, ResponseType, Window,
};

use crate::ffi;

// ── Default format string ───────────────────────────────────────────────────

pub const DEFAULT_FORMAT: &str = "%Y年%m月%d日(%a) %H:%M";

// ── Config ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Config {
    /// Panel label strftime format string.
    pub format: String,
    /// Pango font description for the panel label (empty = theme default).
    pub font: String,
    /// Pango font description for the calendar popup (empty = default).
    pub calendar_font: String,
    /// First day of the week: 0=Mon, 1=Tue, …, 5=Sat, 6=Sun.
    pub week_start: usize,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            format: DEFAULT_FORMAT.to_owned(),
            font: String::new(),
            calendar_font: String::new(),
            week_start: 0,
        }
    }
}

// ── File I/O ─────────────────────────────────────────────────────────────────

fn config_path(plugin: *mut ffi::XfcePanelPlugin) -> Option<PathBuf> {
    unsafe {
        let ptr = ffi::xfce_panel_plugin_save_location(plugin, glib_sys::GTRUE);
        if ptr.is_null() {
            return None;
        }
        let path: PathBuf = CStr::from_ptr(ptr).to_string_lossy().into_owned().into();
        glib_sys::g_free(ptr as glib_sys::gpointer);
        Some(path)
    }
}

pub fn load(plugin: *mut ffi::XfcePanelPlugin) -> Config {
    let Some(path) = config_path(plugin) else {
        return Config::default();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return Config::default();
    };

    let mut map: HashMap<String, String> = text
        .lines()
        .filter_map(|line| {
            let (k, v) = line.split_once('=')?;
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .collect();

    Config {
        format: map.remove("format").unwrap_or_else(|| DEFAULT_FORMAT.to_owned()),
        font: map.remove("font").unwrap_or_default(),
        calendar_font: map.remove("calendar_font").unwrap_or_default(),
        week_start: map
            .remove("week_start")
            .and_then(|v| v.parse::<usize>().ok())
            .map(|v| v.min(6))
            .unwrap_or(0),
    }
}

pub fn save(plugin: *mut ffi::XfcePanelPlugin, cfg: &Config) {
    let Some(path) = config_path(plugin) else { return };

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let Ok(mut f) = fs::File::create(&path) else {
        eprintln!("xfce-jp-cal: cannot write config {path:?}");
        return;
    };
    let _ = writeln!(f, "format={}", cfg.format);
    let _ = writeln!(f, "font={}", cfg.font);
    let _ = writeln!(f, "calendar_font={}", cfg.calendar_font);
    let _ = writeln!(f, "week_start={}", cfg.week_start);
}

// ── Settings dialog ──────────────────────────────────────────────────────────

/// Show the settings dialog. Returns `Some(new_config)` if the user clicked OK.
pub fn show_dialog(
    plugin: *mut ffi::XfcePanelPlugin,
    parent: Option<&impl IsA<Window>>,
    current: &Config,
) -> Option<Config> {
    let dialog = Dialog::with_buttons(
        Some("xfce-jp-cal — 設定"),
        parent,
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[("キャンセル", ResponseType::Cancel), ("OK", ResponseType::Ok)],
    );
    dialog.set_default_response(ResponseType::Ok);

    let content = dialog.content_area();
    let vbox = GtkBox::new(Orientation::Vertical, 8);
    vbox.set_margin_start(12);
    vbox.set_margin_end(12);
    vbox.set_margin_top(12);
    vbox.set_margin_bottom(12);
    content.pack_start(&vbox, true, true, 0);

    // ── Format entry row ─────────────────────────────────────────────────
    let fmt_entry = build_format_section(&vbox, &current.format);

    // ── Font selectors ───────────────────────────────────────────────────
    vbox.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4);

    add_label(&vbox, "パネル表示フォント:");
    let font_btn = font_row(&vbox, &current.font, "テーマに戻す");

    add_label(&vbox, "カレンダーフォント:");
    let cal_font_btn = font_row(&vbox, &current.calendar_font, "デフォルトに戻す");

    // ── Week start day ───────────────────────────────────────────────────
    vbox.pack_start(&gtk::Separator::new(Orientation::Horizontal), false, false, 4);

    let week_combo = build_week_start_section(&vbox, current.week_start);

    // ── Run dialog ───────────────────────────────────────────────────────
    dialog.show_all();
    let response = dialog.run();

    let new_format = fmt_entry.text().to_string();
    let new_font = font_btn.font().map(|s| s.to_string()).unwrap_or_default();
    let new_cal_font = cal_font_btn.font().map(|s| s.to_string()).unwrap_or_default();
    let new_week_start = week_combo.active().unwrap_or(0) as usize;
    dialog.close();

    if response == ResponseType::Ok {
        let cfg = Config {
            format: if new_format.is_empty() {
                DEFAULT_FORMAT.to_owned()
            } else {
                new_format
            },
            font: new_font,
            calendar_font: new_cal_font,
            week_start: new_week_start,
        };
        save(plugin, &cfg);
        Some(cfg)
    } else {
        None
    }
}

// ── Dialog helper functions ──────────────────────────────────────────────────

fn add_label(vbox: &GtkBox, text: &str) {
    let label = Label::new(Some(text));
    label.set_halign(Align::Start);
    vbox.pack_start(&label, false, false, 0);
}

/// Create a format entry row with newline button, live preview, and help text.
fn build_format_section(vbox: &GtkBox, current_format: &str) -> Entry {
    add_label(vbox, "表示フォーマット (strftime):");

    let row = GtkBox::new(Orientation::Horizontal, 4);
    let entry = Entry::new();
    entry.set_text(current_format);
    entry.set_activates_default(true);
    entry.set_hexpand(true);
    row.pack_start(&entry, true, true, 0);

    // Newline insert button.
    let newline_btn = gtk::Button::with_label("↵ 改行");
    newline_btn.set_tooltip_text(Some("改行記号 \"\\n\" をカーソル位置に挿入します"));
    {
        let entry = entry.clone();
        newline_btn.connect_clicked(move |_| {
            let pos = entry.position();
            entry.insert_text("\\n", &mut entry.position());
            entry.set_position(pos + 2);
        });
    }
    row.pack_start(&newline_btn, false, false, 0);
    vbox.pack_start(&row, false, false, 0);

    // Live preview.
    let preview = Label::new(None);
    preview.set_halign(Align::Start);
    vbox.pack_start(&preview, false, false, 0);
    {
        let preview = preview.clone();
        let entry_clone = entry.clone();
        let update = move || {
            let raw = entry_clone.text().to_string();
            let fmt = raw.replace("\\n", "\n");
            let now = chrono::Local::now();
            let text = std::panic::catch_unwind(|| now.format(&fmt).to_string())
                .unwrap_or_else(|_| "不正なフォーマット".into());
            let escaped = text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            preview.set_markup(&format!(
                "<span foreground='gray' size='small'>プレビュー: {escaped}</span>"
            ));
        };
        let update_clone = update.clone();
        entry.connect_changed(move |_| update_clone());
        update();
    }

    // Help text.
    let help = Label::new(None);
    help.set_halign(Align::Start);
    help.set_markup(
        "<span size='small' foreground='gray'>\
         %Y=年  %m=月  %d=日  %H=時(24h)  %M=分  %S=秒\n\
         %a=曜日略称  %A=曜日  \\n=改行\
         </span>",
    );
    vbox.pack_start(&help, false, false, 4);

    entry
}

/// Create a FontButton row with a reset button. Returns the FontButton.
fn font_row(vbox: &GtkBox, current: &str, reset_label: &str) -> FontButton {
    let row = GtkBox::new(Orientation::Horizontal, 4);
    let btn = FontButton::new();
    if !current.is_empty() {
        btn.set_font(current);
    }
    btn.set_hexpand(true);
    row.pack_start(&btn, true, true, 0);

    let reset = gtk::Button::with_label(reset_label);
    {
        let btn = btn.clone();
        reset.connect_clicked(move |_| btn.set_font("Sans 11"));
    }
    row.pack_start(&reset, false, false, 0);
    vbox.pack_start(&row, false, false, 0);
    btn
}

/// Create the week-start-day combo box. Returns the ComboBoxText.
fn build_week_start_section(vbox: &GtkBox, current: usize) -> gtk::ComboBoxText {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    let label = Label::new(Some("週の始まり:"));
    label.set_halign(Align::Start);
    row.pack_start(&label, false, false, 0);

    let combo = gtk::ComboBoxText::new();
    for day in &["月曜", "火曜", "水曜", "木曜", "金曜", "土曜", "日曜"] {
        combo.append_text(day);
    }
    combo.set_active(Some(current as u32));
    row.pack_start(&combo, false, false, 0);
    vbox.pack_start(&row, false, false, 0);
    combo
}
