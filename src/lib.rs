// xfce-jp-cal — Xfce4 panel plugin entry point.
//
// Exports xfce_panel_module_construct as required by libxfce4panel-2.0.

mod calendar;
mod ffi;
mod holidays;
mod plugin;
mod settings;

use std::ffi::{c_char, c_int};

use ffi::XfcePanelPlugin;

/// Entry point called by xfce4-panel to create the plugin instance.
///
/// # Safety
/// Called from C with the standard xfce4-panel constructor arguments.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn xfce_panel_module_construct(
    xpp_name: *const c_char,
    xpp_unique_id: c_int,
    xpp_display_name: *const c_char,
    xpp_comment: *const c_char,
    xpp_arguments: *mut *mut c_char,
    xpp_screen: *mut gdk_sys::GdkScreen,
) -> *mut XfcePanelPlugin {
    if xpp_screen.is_null() || xpp_name.is_null() || xpp_unique_id == -1 {
        return std::ptr::null_mut();
    }

    // The panel wrapper has already called gtk_init(), but gtk-rs keeps a
    // separate Rust-side flag that must be set before any widget construction.
    gtk::set_initialized();

    let plugin = gobject_sys::g_object_new(
        ffi::xfce_type_panel_plugin(),
        c"name".as_ptr(),         xpp_name,
        c"unique-id".as_ptr(),    xpp_unique_id,
        c"display-name".as_ptr(), xpp_display_name,
        c"comment".as_ptr(),      xpp_comment,
        c"arguments".as_ptr(),    xpp_arguments,
        std::ptr::null::<c_char>(),
    ) as *mut XfcePanelPlugin;

    if plugin.is_null() {
        return std::ptr::null_mut();
    }

    if let Err(e) = std::panic::catch_unwind(|| plugin::setup(plugin)) {
        eprintln!("xfce-jp-cal: panic in setup: {e:?}");
    }

    plugin
}
