//! The sounds saved under names, and choosing and changing them. Both players choose from the same ones.

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use vioplay_core::{
    sounds::{Saved, Sound, Sounds},
    store,
};
use crate::session::{data_folder, of, Music, Session};

pub struct Store(Mutex<Sounds>);

impl Store {
    pub fn load() -> Store {
        Store(Mutex::new(store::load(&data_folder().join("sounds.json"))))
    }

    fn change<T>(&self, change: impl FnOnce(&mut Sounds) -> T) -> Option<T> {
        let mut sounds = self.0.lock().ok()?;
        let result = change(&mut sounds);
        let _ = store::save(&data_folder().join("sounds.json"), &*sounds);
        Some(result)
    }
}

/// Both players hear of it: either may be using the one that changed.
fn tell(app: &AppHandle, name: String, now: Option<(String, Sound)>) {
    for session in [app.state::<Session>().inner(), &app.state::<Music>().inner().0] {
        let (name, now) = (name.clone(), now.clone());
        session.change(move |player| player.sound_changed(&name, now.as_ref().map(|(n, s)| (n.as_str(), *s))));
    }
    let _ = app.emit("sounds-changed", ());
}

#[tauri::command]
pub fn sound_list(sounds: State<Store>) -> Vec<Saved> {
    sounds.0.lock().map(|s| s.saved.clone()).unwrap_or_default()
}

/// Sliders moved by hand. `keep` is set when the slider is let go of.
#[tauri::command]
pub fn set_sound(window: WebviewWindow, sound: Sound, keep: bool) {
    let session = of(&window);
    if keep {
        session.change(move |player| player.set_sound(None, sound));
    } else {
        session.send(move |player, _| player.set_sound(None, sound));
    }
}

#[tauri::command]
pub fn sound_pick(window: WebviewWindow, sounds: State<Store>, name: String) {
    let found = sounds.0.lock().ok().and_then(|s| s.get(&name));
    if let Some(sound) = found {
        of(&window).change(move |player| player.set_sound(Some(&name), sound));
    }
}

#[tauri::command]
pub fn sound_save(window: WebviewWindow, sounds: State<Store>, name: String, sound: Sound) {
    let Some(Some(name)) = sounds.change(|s| s.save(&name, sound)) else { return };
    let chosen = name.clone();
    of(&window).change(move |player| player.set_sound(Some(&chosen), sound));
    tell(window.app_handle(), name.clone(), Some((name, sound.clamped())));
}

/// False when the new name is taken or empty.
#[tauri::command]
pub fn sound_rename(app: AppHandle, sounds: State<Store>, name: String, to: String) -> bool {
    let renamed = sounds.change(|s| s.rename(&name, &to).and_then(|to| s.get(&to).map(|sound| (to, sound)))).flatten();
    let done = renamed.is_some();
    if done {
        tell(&app, name, renamed);
    }
    done
}

#[tauri::command]
pub fn sound_delete(app: AppHandle, sounds: State<Store>, name: String) {
    sounds.change(|s| s.remove(&name));
    tell(&app, name, None);
}
