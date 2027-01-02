//! The StarVizion application: wires input, StarCalc, rendering, VR and the provider endpoint
//! together, and hosts the editor.

// WHY: a release build on Windows is a GUI app; without this, a console window opens beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// WHY: `deny`, not `forbid`, so that three places may make unsafe calls, and no other: for OpenGL
// `own_window::create_gl`, for the context, its surface and its functions (D47), and `gpu_effects`, which
// draws with it (D70); and `main_screen` on Windows, which asks where the taskbar is not (D90).
#![deny(unsafe_code)]

mod app;
mod area_rows;
mod arrangement;
mod axis_receptor;
mod backup_page;
mod backups;
mod browser;
mod button_blocks;
mod button_values;
mod card;
mod card_pictures;
mod colour_picker;
mod custom_shape;
mod device_icon;
mod device_names;
mod devices;
mod direction_row;
mod each_button;
mod editor_tab;
mod editor_view;
mod effects;
mod engram_formulas;
mod engram_rows;
mod engram_starcalc;
mod example_picture;
mod exchange;
mod folders;
mod follow;
mod fonts;
mod glia_rows;
mod gpu_effects;
mod gradient_bar;
mod graph_editor;
mod graph_view;
mod history;
mod holoframe_cards;
mod input_sources;
mod install_count;
mod kinesis_rows;
mod library_panel;
mod library_view;
mod main_screen;
mod many_buttons;
mod mixed_chat;
mod multiplier;
mod new_vizlet_place;
mod node_panel;
mod notice;
mod number_box;
mod off_screen;
mod output_log;
mod own_window;
mod per_second;
mod pieces;
mod pin_names;
mod placement;
mod plugin_connection;
mod plugins;
mod problems;
mod runtime;
mod screen_pointer;
mod settings_dialog;
mod settings_file;
mod settled;
mod shell;
mod show_when_rows;
mod signal_reach;
mod signal_table;
mod size_lock;
mod sounds;
mod starcalc_area;
mod still;
mod storage;
mod streams;
mod synapse_area;
mod synapse_check;
mod synapse_rows;
mod synapse_starcalc;
mod synapse_step;
mod templates;
mod text_size;
mod theme;
mod twitch_chat;
mod ui_layout;
mod unplugged;
mod update_notice;
mod updates;
mod visible;
mod vizlet_picture;
mod vizlet_windows;
mod when_met;
mod when_pressed;
mod window_icon;
mod window_panel;
mod youtube_chat;

use std::io::IsTerminal;

use app::StarVizionApp;
use folders::Folders;
use off_screen::OffScreenLink;
use output_log::OutputLog;
use std::sync::{Arc, PoisonError};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use ui_layout::LayoutFile;
use updates::{RestartLink, Updates};

use egui_winit::winit::event_loop::{EventLoop, EventLoopBuilder};
use own_window::{Host, MainWindowLink, MonitorsLink, OwnWindowsLink};

/// The renderer under egui (D32). On Windows, wgpu's surfaces are opaque on the desktop, so a
/// Vizlet window would show a white background; OpenGL keeps it transparent there, in OBS and in
/// Desktop+. Linux keeps wgpu, which is transparent on KDE Plasma.
#[cfg(windows)]
const RENDERER: eframe::Renderer = eframe::Renderer::Glow;
#[cfg(not(windows))]
const RENDERER: eframe::Renderer = eframe::Renderer::Wgpu;

/// What Linux knows StarVizion's windows by. It is the name of `packaging/starvizion.desktop`, so the taskbar shows them
/// as that program.
const APP_ID: &str = "starvizion";

fn main() -> eframe::Result {
    let output_log = OutputLog::default();
    install_logging(&output_log);
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "StarVizion starting");
    let folders = match Folders::from_arguments(std::env::args_os().skip(1)) {
        Ok(folders) => folders,
        Err(message) => return notice::show(message),
    };
    // WHY: held until StarVizion ends, so a second one is refused.
    let lock = match folders.lock() {
        Ok(Some(lock)) => lock,
        Ok(None) => return notice::show("StarVizion is already running.".to_owned()),
        Err(message) => return notice::show(message),
    };
    let (layout_file, layout) = LayoutFile::load(&folders);
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("StarVizion")
        .with_icon(window_icon::application())
        .with_app_id(APP_ID)
        .with_inner_size([1400.0, 860.0])
        .with_min_inner_size([960.0, 600.0])
        // WHY: eframe gives every window a transparent surface only if the main window has
        // one, and Vizlet windows need it. The main window's panels keep it opaque.
        .with_transparent(true);
    if let Some(window) = layout.placement.window {
        viewport = viewport
            .with_position([window.x, window.y])
            .with_inner_size([window.width, window.height])
            .with_maximized(window.maximized);
    }
    let options = eframe::NativeOptions {
        renderer: RENDERER,
        viewport,
        ..Default::default()
    };
    // WHY: Vizlet windows are drawn outside eframe's repaint cycle (D47, own_window.rs). winit
    // allows one event loop per process, so StarVizion owns it and runs eframe inside it, drawing
    // the Vizlet windows between eframe's events. Otherwise the same as `run_native`.
    let mut event_loop = EventLoop::<eframe::UserEvent>::with_user_event();
    choose_window_system(&mut event_loop);
    let event_loop = event_loop.build()?;
    let link = OwnWindowsLink::default();
    let app_link = Arc::clone(&link);
    let monitors = MonitorsLink::default();
    let app_monitors = Arc::clone(&monitors);
    let main_window = MainWindowLink::default();
    let app_main_window = Arc::clone(&main_window);
    let off_screen = OffScreenLink::default();
    let app_off_screen = Arc::clone(&off_screen);
    let restart = RestartLink::default();
    let app_restart = Arc::clone(&restart);
    let eframe = eframe::create_native(
        "StarVizion",
        options,
        Box::new(move |creation| {
            let layout = (layout_file, layout);
            let links = (app_link, app_monitors, Some(app_off_screen));
            let window = creation
                .winit_window()
                .map(Arc::downgrade)
                .unwrap_or_default();
            app_main_window.get_or_init(|| window.clone());
            let context = &creation.egui_ctx;
            let updates = Updates::start(context, &folders, app_restart);
            let app =
                StarVizionApp::new(context, output_log, folders, layout, links, window, updates);
            Ok(Box::new(app))
        }),
        &event_loop,
    );
    event_loop.run_app(&mut Host::new(
        eframe,
        link,
        monitors,
        main_window,
        off_screen,
    ))?;
    // WHY: everything is saved by now, and the new version is refused while this one has the data folder.
    drop(lock);
    start_new_version(&restart);
    Ok(())
}

/// Starts the version that an update put in place of this one, if there was an update.
fn start_new_version(restart: &RestartLink) {
    let new = (restart.lock().unwrap_or_else(PoisonError::into_inner)).take();
    if let Some(mut new) = new
        && let Err(error) = new.spawn()
    {
        tracing::error!("StarVizion was updated, but could not be started again: {error}");
    }
}

/// On Linux, every window opens through X11 when an X11 display answers: XWayland on a Wayland
/// desktop, KDE Plasma and GNOME alike, or an X11 session. Without one, native Wayland (D52).
///
/// WHY: Wayland lets no window stay on top, place itself or learn where it is, so a Vizlet would
/// not stay over the game, could not be dragged and would not reopen where it was left. winit
/// allows one event loop per process and one try at making it, so the main window goes through
/// X11 too, and the display is asked first.
#[cfg(target_os = "linux")]
fn choose_window_system(event_loop: &mut EventLoopBuilder<eframe::UserEvent>) {
    use egui_winit::winit::platform::x11::EventLoopBuilderExtX11 as _;
    if screen_pointer::x11_answers() {
        event_loop.with_x11();
        tracing::info!("windows open through X11 (XWayland on a Wayland desktop)");
    } else {
        tracing::warn!(
            "no X11 display (XWayland): Vizlet windows cannot stay on top, be dragged or reopen \
             where they were left"
        );
    }
}

#[cfg(not(target_os = "linux"))]
fn choose_window_system(_: &mut EventLoopBuilder<eframe::UserEvent>) {}

/// Log lines go to the console and to the Output Log drawer (D19).
fn install_logging(output_log: &OutputLog) {
    let console = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(std::io::stderr().is_terminal());
    tracing_subscriber::registry()
        .with(LevelFilter::INFO)
        .with(console)
        .with(output_log.layer())
        .init();
}
