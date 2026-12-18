//! BatPlayer — a modern cross-platform media player.
//!
//! Milestone 2: libmpv renders into the native child window created by
//! [`platform`], and the transparent webview layered above it carries the
//! HTML controls. The frontend never touches mpv: it calls the commands in
//! [`commands`] and listens for [`player::PlayerEvent`]s.

mod commands;
pub mod history;
pub(crate) mod media_scan;
pub mod open_with;
pub mod platform;
mod player;
pub(crate) mod playlist;
pub(crate) mod settings;
pub mod storage;

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use tauri::{
    LogicalPosition, LogicalSize, Manager, WebviewUrl, WindowEvent, webview::WebviewBuilder,
};

use player::Player;

#[cfg(debug_assertions)]
mod autotest;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // File arguments this process was launched with (Explorer ▸ "Open with",
    // file-association double-clicks). The single-instance plugin below only
    // reports SECOND launches, so this process's own argv is captured here;
    // consumed by the webview's boot pull in setup.
    let cwd = std::env::current_dir();
    let boot_files =
        open_with::open_file_candidates(&std::env::args().collect::<Vec<_>>(), cwd.as_deref().ok());

    tauri::Builder::default()
        // Registered first by plugin convention: a second launch (chosen
        // while BatPlayer already runs) forwards its "Open with" arguments
        // to this instance instead of opening a bare second player.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            open_with::forward_launch(app, argv, std::path::Path::new(&cwd));
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::load_file,
            commands::save_position,
            commands::resolve_media_paths,
            open_with::take_pending_open_files,
            commands::autotest_scene_names,
            commands::autotest_log,
            commands::play_pause,
            commands::set_paused,
            commands::stop,
            commands::seek_to,
            commands::seek_by,
            commands::set_volume,
            commands::set_mute,
            commands::set_speed,
            commands::set_stream_quality,
            commands::cycle_audio,
            commands::cycle_subtitle,
            commands::add_subtitle_file,
            commands::track_list,
            commands::chapter_list,
            commands::set_audio_track,
            commands::set_subtitle_track,
            commands::change_sub_delay,
            commands::change_audio_delay,
            commands::jump_chapter,
            commands::frame_step,
            commands::set_mpv_option,
            commands::read_text_file,
            commands::write_text_file,
            commands::screenshot,
            commands::recent_files,
            commands::clear_history,
            commands::get_settings,
            commands::set_settings,
            commands::get_playlist,
            commands::save_playlist,
            commands::set_playlist_dock,
            commands::open_external,
            commands::check_ytdlp,
            commands::read_clipboard_text,
            commands::write_clipboard_text,
        ])
        .setup(|app| {
            // The window itself must stay OPAQUE: on Windows, Tauri's
            // window-level transparency (DWM blur-behind) prevents native
            // child windows from compositing, which would hide the video
            // surface entirely. Transparency lives on the webview only, so
            // the HTML controls overlay the native video surface below them.
            let window = tauri::Window::builder(app, "main")
                .title("BatPlayer")
                .inner_size(1280.0, 720.0)
                .min_inner_size(640.0, 360.0)
                .decorations(false)
                .center()
                .build()?;

            let webview = WebviewBuilder::new("main", WebviewUrl::App(Default::default()))
                .transparent(true)
                .auto_resize();
            window.add_child(
                webview,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(1280.0, 720.0),
            )?;

            // Native surface that mpv renders into. It stays below the
            // transparent webview so the HTML controls overlay the video.
            let surface = platform::VideoSurface::attach(&window)?;
            surface.resize_to_fit()?;
            app.manage(surface.clone());

            // The runtime's frameless drag-resize ring only attaches for
            // windows that own their webview content; ours is added with
            // add_child, so attach the equivalent ring ourselves. Without it
            // the transparent webview eats every WM_NCHITTEST at the window
            // edges: no edge-drag resizing, no Snap-by-drag. Degradable, so a
            // failure is logged instead of failing the boot.
            #[cfg(target_os = "windows")]
            if let Err(err) = platform::attach_resize_ring(&window) {
                eprintln!("failed to attach the frameless resize ring: {err}");
            }

            // mpv owns the surface from here on; its event thread forwards
            // property changes to the webview as `player-event`s. The
            // persisted volume/mute/speed are applied before any event can
            // arrive.
            let data_dir = app.path().app_data_dir()?;
            let settings = settings::Settings::open(&data_dir);
            let doc = settings.document();
            let audio = doc.audio;
            app.manage(Player::new(
                surface.wid()?,
                app.handle().clone(),
                audio,
                doc.playback.speed,
                doc.playback.auto_load_subtitles,
                &doc.playback.stream_quality,
            )?);

            let app_handle = app.handle().clone();
            let resize_gen = Arc::new(AtomicU64::new(0));
            window.on_window_event(move |event| {
                if let WindowEvent::Resized(_) = event {
                    if let Err(err) = surface.resize_to_fit() {
                        eprintln!("failed to resize the video surface: {err}");
                    }
                    // The fullscreen transition settles its client size over
                    // several events, and mpv's `wid` renderer can latch onto a
                    // transient one and keep presenting at that stale geometry
                    // (picture top-left, rest of the screen black). Debounce
                    // using a generation counter so only the final resize in a
                    // burst nudges mpv to re-read the settled size.
                    let generation = resize_gen.fetch_add(1, Ordering::Relaxed) + 1;
                    let current_gen = Arc::clone(&resize_gen);
                    let nudger = surface.clone();
                    let handle = app_handle.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(250));
                        if current_gen.load(Ordering::Relaxed) != generation {
                            return;
                        }
                        let _ = handle.run_on_main_thread(move || {
                            if let Err(err) = nudger.force_repaint() {
                                eprintln!("failed to nudge the video surface: {err}");
                            }
                        });
                    });
                }
            });

            // Persisted recent-files state for the File menu (Milestone 3),
            // plus the resume points and audio settings read above.
            app.manage(history::History::open(&data_dir));
            app.manage(settings);
            // Persisted queue state for the playlist panel (0.2.0), read
            // with the same graceful degradation as history and settings.
            app.manage(playlist::Playlist::open(&data_dir));

            // Hand this launch's own command-line media paths to the open-with
            // queue (delivered on the webview's boot pull), then publish the
            // state so second-instance callbacks can push to it.
            let pending = open_with::PendingOpenFiles::default();
            pending.enqueue(app.handle(), boot_files);
            app.manage(pending);

            // Optional env-var driven self-test (scripts/autotest.ps1).
            #[cfg(debug_assertions)]
            autotest::kick(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running BatPlayer");
}
