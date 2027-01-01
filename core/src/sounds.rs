//! Sound as the viewer sets it: one overall level and ten bands, and the sets of these that were saved under a name.

use serde::{Deserialize, Serialize};

/// dB. The overall level is against the film or song as it is; 0 everywhere changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub preamp: f32,
    /// 60, 170, 310, 600 Hz, 1, 3, 6, 12, 14 and 16 kHz.
    pub bands: [f32; 10],
}

impl Sound {
    /// Inside what the sliders show and libVLC accepts.
    pub fn clamped(self) -> Sound {
        let held = |v: f32, top: f32| if v.is_finite() { v.clamp(-12.0, top) } else { 0.0 };
        Sound { preamp: held(self.preamp, 8.0), bands: self.bands.map(|v| held(v, 12.0)) }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Saved { pub name: String, pub sound: Sound }

/// The sounds saved under names; films and songs choose from the same ones.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sounds { pub saved: Vec<Saved> }

fn tidy(name: &str) -> Option<String> {
    let name: String = name.trim().chars().take(30).collect();
    (!name.is_empty()).then(|| name.trim_end().to_string())
}

impl Sounds {
    pub fn get(&self, name: &str) -> Option<Sound> {
        self.saved.iter().find(|s| s.name == name).map(|s| s.sound)
    }

    /// Returns the name it was kept under; the same name again replaces.
    pub fn save(&mut self, name: &str, sound: Sound) -> Option<String> {
        let name = tidy(name)?;
        let sound = sound.clamped();
        match self.saved.iter_mut().find(|s| s.name == name) {
            Some(found) => found.sound = sound,
            None => self.saved.push(Saved { name: name.clone(), sound }),
        }
        Some(name)
    }

    /// None when there is no such sound or the new name is taken.
    pub fn rename(&mut self, name: &str, to: &str) -> Option<String> {
        let to = tidy(to)?;
        if to != name && self.get(&to).is_some() {
            return None;
        }
        self.saved.iter_mut().find(|s| s.name == name)?.name = to.clone();
        Some(to)
    }

    pub fn remove(&mut self, name: &str) {
        self.saved.retain(|s| s.name != name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(preamp: f32) -> Sound {
        Sound { preamp, ..Sound::default() }
    }

    #[test]
    fn values_out_of_range_are_pulled_back() {
        let mut bands = [0.0; 10];
        (bands[0], bands[1], bands[2]) = (99.0, -99.0, f32::NAN);
        let sound = Sound { preamp: 99.0, bands }.clamped();
        assert_eq!((sound.preamp, sound.bands[0], sound.bands[1], sound.bands[2]), (8.0, 12.0, -12.0, 0.0));
    }

    #[test]
    fn saving_under_a_name_again_replaces_it_and_blank_names_are_refused() {
        let mut sounds = Sounds::default();
        assert_eq!(sounds.save("  Cans  ", with(1.0)).as_deref(), Some("Cans"));
        assert_eq!(sounds.save("Cans", with(2.0)).as_deref(), Some("Cans"));
        assert_eq!(sounds.save("   ", with(3.0)), None);
        assert_eq!((sounds.saved.len(), sounds.get("Cans").map(|s| s.preamp)), (1, Some(2.0)));
        assert_eq!(sounds.save(&"x".repeat(90), with(0.0)).unwrap().chars().count(), 30);
    }

    #[test]
    fn a_saved_sound_can_be_renamed_and_removed_but_not_onto_another() {
        let mut sounds = Sounds::default();
        sounds.save("a", with(1.0));
        sounds.save("b", with(2.0));
        assert_eq!(sounds.rename("a", "b"), None);
        assert_eq!(sounds.rename("missing", "c"), None);
        assert_eq!(sounds.rename("a", " c ").as_deref(), Some("c"));
        sounds.remove("b");
        assert_eq!(sounds.saved.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["c"]);
    }
}
