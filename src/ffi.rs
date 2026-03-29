// Raw FFI bindings for libxfce4panel-2.0
//
// Only the symbols actually used by this plugin are declared here.
// All GObject/GTK types use opaque pointer representations.

#![allow(non_camel_case_types, dead_code)]

use glib_sys::{gboolean, GType};
use gobject_sys::GObject;
use gtk_sys::GtkWidget;
use std::os::raw::{c_char, c_int};

// ── Opaque types ────────────────────────────────────────────────────────────

#[repr(C)]
pub struct XfcePanelPlugin {
    _parent: GObject,
}

// ── Symbols from libxfce4panel-2.0 ──────────────────────────────────────────

#[link(name = "xfce4panel-2.0")]
extern "C" {
    pub fn xfce_panel_plugin_get_type() -> GType;

    /// Add a widget that can receive button-press events for the plugin.
    pub fn xfce_panel_plugin_add_action_widget(
        plugin: *mut XfcePanelPlugin,
        widget: *mut GtkWidget,
    );

    /// Show the "Configure" item in the plugin's right-click menu.
    pub fn xfce_panel_plugin_menu_show_configure(plugin: *mut XfcePanelPlugin);

    /// Block / unblock the panel's autohide while a child menu is open.
    pub fn xfce_panel_plugin_block_menu(plugin: *mut XfcePanelPlugin);
    pub fn xfce_panel_plugin_unblock_menu(plugin: *mut XfcePanelPlugin);

    /// Return path to the plugin's settings file (caller must g_free).
    /// `create` = TRUE to create missing directories.
    pub fn xfce_panel_plugin_save_location(
        plugin: *mut XfcePanelPlugin,
        create: gboolean,
    ) -> *mut c_char;

    /// Return the plugin name (do not free).
    pub fn xfce_panel_plugin_get_name(plugin: *mut XfcePanelPlugin) -> *const c_char;

    /// Return the unique numeric ID assigned by the panel.
    pub fn xfce_panel_plugin_get_unique_id(plugin: *mut XfcePanelPlugin) -> c_int;

    /// Return the current panel orientation (GTK_ORIENTATION_*).
    pub fn xfce_panel_plugin_get_orientation(
        plugin: *mut XfcePanelPlugin,
    ) -> gtk_sys::GtkOrientation;

    /// Return the panel size in pixels (height for horizontal, width for vertical).
    pub fn xfce_panel_plugin_get_size(plugin: *mut XfcePanelPlugin) -> c_int;

    /// Compute the best (x, y) screen position for a popup window attached to
    /// the plugin.  `attach_widget` may be NULL to use the plugin itself.
    /// Must be called after the popup window has been realized (show_all done).
    pub fn xfce_panel_plugin_position_widget(
        plugin: *mut XfcePanelPlugin,
        window: *mut GtkWidget,
        attach_widget: *mut GtkWidget,
        x: *mut c_int,
        y: *mut c_int,
    );
}

// ── XFCE_TYPE_PANEL_PLUGIN helper ───────────────────────────────────────────

pub fn xfce_type_panel_plugin() -> GType {
    unsafe { xfce_panel_plugin_get_type() }
}

// ── Casting helper ──────────────────────────────────────────────────────────

/// Cast a raw GObject pointer to XfcePanelPlugin (unchecked).
///
/// # Safety
/// Caller must ensure `ptr` points to a valid XfcePanelPlugin instance.
pub unsafe fn as_plugin(ptr: *mut gobject_sys::GObject) -> *mut XfcePanelPlugin {
    ptr as *mut XfcePanelPlugin
}

/// Cast XfcePanelPlugin to GObject.
pub fn plugin_as_object(plugin: *mut XfcePanelPlugin) -> *mut gobject_sys::GObject {
    plugin as *mut gobject_sys::GObject
}

/// Cast XfcePanelPlugin to GtkWidget.
pub fn plugin_as_widget(plugin: *mut XfcePanelPlugin) -> *mut GtkWidget {
    plugin as *mut GtkWidget
}
