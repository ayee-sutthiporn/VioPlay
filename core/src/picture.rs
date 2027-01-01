//! Picture and sound presets, the same numbers as the .NET app. 1 is "unchanged" for the picture values.

pub const ASPECTS: &[&str] = &["auto", "16:9", "4:3", "21:9", "fill"];

/// (brightness, contrast, saturation, gamma)
pub fn picture_preset(mode: &str) -> Option<[f32; 4]> {
    Some(match mode {
        "standard" => [1.0, 1.0, 1.0, 1.0],
        "cinema" => [0.92, 1.12, 1.08, 1.0],
        "vivid" => [1.0, 1.12, 1.35, 1.0],
        "night" => [0.8, 0.9, 0.85, 1.0],
        "bright" => [1.15, 1.0, 1.0, 1.2],
        "hdr" => [1.0, 1.05, 1.3, 1.35],
        _ => return None,
    })
}

/// Keeps slider values inside what libVLC accepts.
pub fn clamp_adjust(adjust: [f32; 4]) -> [f32; 4] {
    let ranges = [(0.5, 1.5), (0.5, 1.5), (0.0, 2.0), (0.5, 2.0)];
    std::array::from_fn(|i| if adjust[i].is_finite() { adjust[i].clamp(ranges[i].0, ranges[i].1) } else { 1.0 })
}

/// Overall level and ten bands in dB, as `sounds::Sound` has them. None switches the equalizer off.
pub fn audio_preset(mode: &str) -> Option<(f32, [f32; 10])> {
    Some(match mode {
        "speech" => (-2.0, [-6.0, -3.0, -1.0, 1.0, 3.0, 4.0, 2.0, 0.0, -1.0, -1.0]),
        "bass" => (-3.0, [6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        "loud" => (8.0, [2.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 1.0, 1.0]),
        "night" => (-4.0, [-8.0, -6.0, -3.0, 0.0, 1.0, 1.0, -1.0, -3.0, -4.0, -5.0]),
        "pop" => (-2.0, [-1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0, -1.0, -1.0]),
        "rock" => (-3.0, [5.0, 3.0, 1.0, -1.0, -2.0, 0.0, 2.0, 4.0, 5.0, 5.0]),
        "jazz" => (-2.0, [3.0, 2.0, 1.0, 2.0, -1.0, -1.0, 0.0, 1.0, 2.0, 3.0]),
        "classical" => (-1.0, [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 2.0, 3.0]),
        "electronic" => (-3.0, [5.0, 4.0, 1.0, 0.0, -2.0, 1.0, 0.0, 1.0, 4.0, 5.0]),
        "clear" => (-3.0, [-2.0, -1.0, 0.0, 0.0, 0.0, 2.0, 4.0, 5.0, 6.0, 6.0]),
        _ => return None,
    })
}

/// libVLC 3 does not say whether a film is HDR, so the file name is the only hint.
pub fn looks_hdr(name: &str) -> bool {
    let name = name.to_lowercase();
    let parts: Vec<&str> = name.split(|c: char| !(c.is_ascii_alphanumeric() || c == '+')).collect();
    parts.iter().any(|p| ["hdr", "hdr10", "hdr10+", "hlg", "dv", "dovi", "dolbyvision", "bt2020"].contains(p))
        || parts.windows(2).any(|w| w == ["dolby", "vision"] || w == ["bt", "2020"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdr_is_read_from_whole_words_of_the_name() {
        for name in ["Film.HDR10.mkv", "a Dolby Vision b", "x_HLG"] {
            assert!(looks_hdr(name), "{name}");
        }
        for name in ["Hdrive", "Advent", "film 2020"] {
            assert!(!looks_hdr(name), "{name}");
        }
    }
}
