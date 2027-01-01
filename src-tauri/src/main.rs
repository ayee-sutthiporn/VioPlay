#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod association;
mod delete;
mod library;
mod mini;
mod music;
mod pictures;
mod playlists;
mod secret;
mod session;
mod shape;
mod subtitles;
mod tmdb;
mod update;
mod windows;

use tauri::{Emitter, Manager};

fn main() {
    tauri::Builder::default()
        // must come first: a second start hands its file to the window that is open, and ends
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            // started again with nothing to open, the big window is wanted; a song goes on in the small one
            if args.get(1).is_none() {
                let app = app.clone();
                tauri::async_runtime::spawn_blocking(move || mini::restore(&app));
            }
            if let Some(main) = app.get_webview_window("main").filter(|_| !mini::shown(app)) {
                let _ = main.unminimize();
                let _ = main.set_focus();
            }
            if let Some(path) = args.get(1) {
                let _ = app.emit_to("controls", "open-file", path.clone());
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let video = windows::setup(app)?;
            app.manage(windows::Video(video));
            // before the player, whose thread writes down the song that is on
            app.manage(playlists::Lists::load());
            app.manage(session::Session::start(app.handle().clone(), video));
            app.manage(pictures::Pictures::default());
            app.manage(secret::Room::default());
            app.manage(subtitles::Jobs::default());
            app.manage(shape::Shape::load());
            app.manage(mini::Mini::load());
            // what a job left behind when the app was killed
            let _ = std::fs::remove_dir_all(subtitles::temp());
            association::refresh_icons();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            session::open_path, session::toggle, session::seek_to, session::seek_by, session::set_volume,
            session::toggle_mute, session::set_rate, session::select_audio, session::select_subtitle, session::step,
            session::set_playlist, session::get_settings, session::set_settings,
            session::toggle_fullscreen, session::drag_window, session::startup_file, session::startup_error,
            session::durations, session::close_player, session::jump, session::set_shuffle, session::set_repeat,
            session::queue_paths, session::song_lengths, playlists::get_playlists, playlists::playlist_create,
            playlists::playlist_rename, playlists::playlist_delete, playlists::playlist_add, playlists::playlist_remove,
            playlists::play_playlist, playlists::music_resume, playlists::track_artists,
            mini::mini_open, mini::mini_close, mini::mini_bubble, mini::mini_switch,
            music::track_info, music::track_waves, shape::set_music_window, shape::songs_apart, shape::songs_drag, shape::songs_pop,
            shape::songs_dock, shape::fit_player, library::get_library, library::film_folders, library::add_folder, library::remove_folder,
            library::hide_films, library::removed_films, library::restore_films, delete::delete_preview, delete::delete_films,
            tmdb::tmdb_ready, tmdb::tmdb_built_in, tmdb::film_info, tmdb::film_search, tmdb::film_choose, tmdb::film_image, tmdb::film_details, tmdb::film_groups,
            library::edit_categories, library::lengths, pictures::picture, pictures::preview, session::set_hdr_to_sdr,
            session::delay_subtitle, session::delay_audio, session::set_aspect, session::set_picture_mode, session::set_adjust,
            session::set_audio_mode, session::add_subtitle, session::audio_devices, library::set_card, library::card_entry,
            secret::secret_state, secret::secret_unlock, secret::secret_lock, secret::secret_cards, secret::put_away,
            secret::take_out, secret::encrypt, secret::stow_films, ai::ai_sort, ai::ai_name, ai::film_name, ai::ai_models, association::association_state, association::set_association, subtitles::subtitle_sources, subtitles::subtitle_start, subtitles::subtitle_cancel,
            subtitles::subtitle_exists, subtitles::subtitle_delete,
            update::app_version, update::check_update, update::install_update
        ])
        .run(tauri::generate_context!())
        .expect("error while running VioPlay");
}
