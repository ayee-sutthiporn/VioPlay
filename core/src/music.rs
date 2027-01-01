//! What the music player needs to know about a track: its tags, the picture of its folder, and how it sounds from one
//! moment to the next, for the waves that move with it.

use serde::Serialize;
use std::{fs, path::{Path, PathBuf}};

/// The rate the analyser expects its sound at, one channel.
pub const SAMPLE_RATE: u32 = 22_050;
/// Pictures of the sound per second.
pub const FRAMES_PER_SECOND: u32 = 30;
/// Bars in one picture, from the lowest pitch to the highest.
pub const BANDS: usize = 32;
/// Points of the wave's shape in one picture.
pub const WAVE: usize = 64;
/// Points in the outline of a whole track.
pub const PEAKS: usize = 400;

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Reads what `ffprobe -of json -show_entries format_tags:stream_tags` prints.
pub fn tags(json: &str) -> Tags {
    let found: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    // mp3, flac and m4a keep them on the file, ogg and opus on the sound stream
    let places: Vec<&serde_json::Map<String, serde_json::Value>> = std::iter::once(&found["format"]["tags"])
        .chain(found["streams"].as_array().into_iter().flatten().map(|s| &s["tags"]))
        .filter_map(|t| t.as_object())
        .collect();
    let read = |name: &str| {
        places
            .iter()
            .flat_map(|t| t.iter())
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .find_map(|(_, value)| value.as_str().map(str::trim).filter(|v| !v.is_empty()).map(String::from))
    };
    Tags { title: read("title"), artist: read("artist").or_else(|| read("album_artist")), album: read("album") }
}

/// Reads what `ffprobe -of csv=p=0 -show_entries format=duration` prints: seconds.
pub fn length_ms(printed: &str) -> Option<i64> {
    printed.trim().parse::<f64>().ok().filter(|s| s.is_finite() && *s > 0.0).map(|s| (s * 1000.0).round() as i64)
}

/// The picture kept beside the songs.
pub fn folder_cover(track: &Path) -> Option<PathBuf> {
    let files: Vec<PathBuf> = fs::read_dir(track.parent()?).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    let lower = |part: Option<&std::ffi::OsStr>| part.map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["cover", "folder"].iter().find_map(|name| {
        files
            .iter()
            .find(|f| lower(f.file_stem()) == *name && ["jpg", "jpeg", "png"].contains(&lower(f.extension()).as_str()))
            .cloned()
    })
}

/// How a track sounds, ready to be drawn.
pub struct Picture {
    /// `BANDS` bytes for each moment, lowest pitch first: 0 silent to 255 full.
    pub bars: Vec<u8>,
    /// `WAVE` bytes for each moment: the shape of the sound, 128 in the middle.
    pub wave: Vec<u8>,
    /// `PEAKS` bytes for the whole track, how loud each stretch is: 255 the loudest stretch.
    pub peaks: Vec<u8>,
}

/// Turns sound into pictures, piece by piece, so that a long track is never held in memory whole.
#[derive(Default)]
pub struct Analyzer {
    pending: Vec<f32>,
    bars: Vec<u8>,
    wave: Vec<u8>,
    /// The mean square of each moment.
    loud: Vec<f32>,
}

/// How loud each of `points` stretches of a track is, given the mean square of its moments. It is the average that is
/// taken, not the highest sample: loud records touch full scale all the way through and would come out as a flat block.
/// The result is squared once more against the loudest stretch, so that a quiet verse stands out from a chorus.
fn outline(energy: &[f32], points: usize) -> Vec<u8> {
    let moments = energy.len();
    if moments == 0 {
        return Vec::new();
    }
    let mean: Vec<f32> = (0..points)
        .map(|i| {
            let from = i * moments / points;
            let to = ((i + 1) * moments / points).max(from + 1);
            energy[from..to].iter().sum::<f32>() / (to - from) as f32
        })
        .collect();
    let top = mean.iter().copied().fold(1e-8, f32::max);
    // mean squares are already the square of the loudness
    mean.iter().map(|m| (m / top * 255.0).round() as u8).collect()
}

fn mean_square(sound: impl ExactSizeIterator<Item = f32>) -> f32 {
    let count = sound.len().max(1);
    sound.map(|s| s * s).sum::<f32>() / count as f32
}

/// The points of the small outline in a row of the song list.
pub const ROW: usize = 80;
/// The rate the sound for a row's outline is read at: loudness needs no more.
pub const ROW_RATE: u32 = 4_000;

/// The outline of a track for its row, without the work of the moving waves.
#[derive(Default)]
pub struct Outline {
    energy: Vec<f32>,
}

impl Outline {
    /// A tenth of a second or less at a time.
    pub fn feed(&mut self, samples: &[i16]) {
        for piece in samples.chunks(ROW_RATE as usize / 10) {
            self.energy.push(mean_square(piece.iter().map(|&s| s as f32 / 32768.0)));
        }
    }

    pub fn finish(self) -> Vec<u8> {
        outline(&self.energy, ROW)
    }
}

impl Analyzer {
    pub fn feed(&mut self, samples: &[i16]) {
        self.pending.extend(samples.iter().map(|&s| s as f32 / 32768.0));
        let mut done = 0;
        while self.pending.len() - done >= WINDOW {
            self.picture(done);
            done += HOP;
        }
        self.pending.drain(..done);
    }

    pub fn finish(mut self) -> Picture {
        // the last pieces are shorter than a window: silence fills them up
        let left = self.pending.len().div_ceil(HOP);
        self.pending.resize(left * HOP + WINDOW, 0.0);
        for i in 0..left {
            self.picture(i * HOP);
        }
        let peaks = outline(&self.loud, PEAKS);
        Picture { bars: self.bars, wave: self.wave, peaks }
    }

    /// The loudness and the shape of the moment starting at `from`.
    fn shape(&mut self, from: usize) {
        let sound = &self.pending[from..from + WINDOW];
        self.loud.push(mean_square(sound[..HOP].iter().copied()));
        // begun where the wave crosses upwards, a steady tone stands still instead of sliding about
        let span = WAVE * STEP;
        let start = (1..WINDOW - span).find(|&i| sound[i - 1] < 0.0 && sound[i] >= 0.0).unwrap_or(0);
        self.wave.extend((0..WAVE).map(|i| (128.0 + sound[start + i * STEP] * 127.0).round().clamp(0.0, 255.0) as u8));
    }

    fn picture(&mut self, from: usize) {
        self.shape(from);
        let mut real = [0.0f32; WINDOW];
        let mut imaginary = [0.0f32; WINDOW];
        for (i, out) in real.iter_mut().enumerate() {
            // Hann: without it a single tone smears over every bar
            let shade = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos();
            *out = self.pending[from + i] * shade;
        }
        fourier(&mut real, &mut imaginary);
        let bin = |band: usize| {
            let hz = LOWEST * (HIGHEST / LOWEST).powf(band as f32 / BANDS as f32);
            hz * WINDOW as f32 / SAMPLE_RATE as f32
        };
        for band in 0..BANDS {
            let first = (bin(band) as usize).clamp(1, WINDOW / 2 - 1);
            let last = (bin(band + 1) as usize).clamp(first + 1, WINDOW / 2);
            let strength = (first..last).map(|i| real[i].hypot(imaginary[i]) * 4.0 / WINDOW as f32).fold(0.0, f32::max);
            // music has far less in the high pitches: they are lifted by 3 dB an octave so that they move too
            let tilt = 3.0 * (first as f32 * SAMPLE_RATE as f32 / WINDOW as f32 / 1000.0).log2();
            let level = (20.0 * strength.max(1e-6).log10() + tilt + RANGE) / RANGE;
            self.bars.push((level.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
}

const WINDOW: usize = 1024;
const HOP: usize = (SAMPLE_RATE / FRAMES_PER_SECOND) as usize;
/// Samples from one point of the wave's shape to the next.
const STEP: usize = 4;
const LOWEST: f32 = 40.0;
const HIGHEST: f32 = 11_000.0;
/// Decibels between an empty bar and a full one.
const RANGE: f32 = 60.0;

/// The fast Fourier transform, in place; the length is a power of two.
fn fourier(real: &mut [f32; WINDOW], imaginary: &mut [f32; WINDOW]) {
    let bits = WINDOW.trailing_zeros();
    for i in 0..WINDOW {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            real.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= WINDOW {
        let angle = -std::f32::consts::TAU / size as f32;
        for k in 0..size / 2 {
            let (sine, cosine) = (angle * k as f32).sin_cos();
            for start in (0..WINDOW).step_by(size) {
                let (a, b) = (start + k, start + k + size / 2);
                let (x, y) = (real[b] * cosine - imaginary[b] * sine, real[b] * sine + imaginary[b] * cosine);
                real[b] = real[a] - x;
                imaginary[b] = imaginary[a] - y;
                real[a] += x;
                imaginary[a] += y;
            }
        }
        size *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, seconds: f32, level: f32) -> Vec<i16> {
        (0..(SAMPLE_RATE as f32 * seconds) as usize)
            .map(|i| ((i as f32 * hz * std::f32::consts::TAU / SAMPLE_RATE as f32).sin() * level * 32767.0) as i16)
            .collect()
    }

    fn analyse(samples: &[i16]) -> Vec<u8> {
        let mut analyzer = Analyzer::default();
        for piece in samples.chunks(1000) {
            analyzer.feed(piece);
        }
        analyzer.finish().bars
    }

    fn picture_of(samples: &[i16]) -> Picture {
        let mut analyzer = Analyzer::default();
        analyzer.feed(samples);
        analyzer.finish()
    }

    #[test]
    fn keeps_the_shape_of_the_wave_starting_as_it_rises() {
        let still = picture_of(&vec![0; SAMPLE_RATE as usize]);
        assert_eq!(still.wave.len(), 30 * WAVE);
        assert!(still.wave.iter().all(|&v| v == 128));
        let wave = picture_of(&tone(200.0, 1.0, 0.8)).wave;
        for frame in wave.chunks(WAVE).take(20) {
            assert!(frame.iter().any(|&v| v > 200) && frame.iter().any(|&v| v < 56), "{frame:?}");
            assert!((128..160).contains(&frame[0]) && frame[1] > frame[0], "{frame:?}");
        }
    }

    #[test]
    fn outlines_the_whole_track_in_a_fixed_number_of_points() {
        let mut samples = tone(440.0, 3.0, 0.1);
        samples.extend(tone(440.0, 3.0, 0.4));
        let peaks = picture_of(&samples).peaks;
        assert_eq!(peaks.len(), PEAKS);
        // measured against the loudest moment, so that a quiet track is still seen
        // a quarter as loud is a sixteenth as tall
        assert!(peaks[PEAKS - 10] > 250 && (12..20).contains(&peaks[10]), "{} {}", peaks[10], peaks[PEAKS - 10]);
        assert_eq!(picture_of(&tone(440.0, 0.1, 0.5)).peaks.len(), PEAKS);
        assert!(picture_of(&[]).peaks.is_empty());
    }

    #[test]
    fn a_loud_record_that_clips_everywhere_still_has_a_shape() {
        // both halves reach full scale, one only now and then
        let mut samples = tone(440.0, 3.0, 0.5);
        for sample in samples.iter_mut().step_by(500) {
            *sample = i16::MAX;
        }
        samples.extend(tone(440.0, 3.0, 1.0));
        let peaks = picture_of(&samples).peaks;
        assert!(peaks[10] < 100 && peaks[PEAKS - 10] > 250, "{} {}", peaks[10], peaks[PEAKS - 10]);
        let mut row = Outline::default();
        row.feed(&samples);
        let row = row.finish();
        assert_eq!(row.len(), ROW);
        assert!(row[5] < 100 && row[ROW - 5] > 250, "{row:?}");
        assert!(Outline::default().finish().is_empty());
    }

    fn loudest(frame: &[u8]) -> usize {
        (0..frame.len()).max_by_key(|&i| frame[i]).unwrap()
    }

    #[test]
    fn gives_a_picture_of_all_the_bars_for_every_thirtieth_of_a_second() {
        let bars = analyse(&tone(440.0, 2.0, 0.5));
        assert_eq!(bars.len(), 60 * BANDS);
    }

    #[test]
    fn silence_is_flat_and_a_higher_pitch_lights_a_bar_further_right() {
        assert!(analyse(&vec![0; SAMPLE_RATE as usize]).iter().all(|&b| b == 0));
        let (low, high) = (analyse(&tone(100.0, 1.0, 0.5)), analyse(&tone(4000.0, 1.0, 0.5)));
        let (low, high) = (loudest(&low[10 * BANDS..11 * BANDS]), loudest(&high[10 * BANDS..11 * BANDS]));
        assert!(low < 10 && high > 20, "{low} {high}");
    }

    #[test]
    fn a_louder_tone_stands_taller() {
        let (soft, loud) = (analyse(&tone(1000.0, 1.0, 0.05)), analyse(&tone(1000.0, 1.0, 0.8)));
        let peak = |bars: &[u8]| bars[10 * BANDS..11 * BANDS].iter().copied().max().unwrap();
        assert!(peak(&loud) > peak(&soft) + 40);
    }

    #[test]
    fn reads_tags_from_the_container_or_the_stream_whatever_their_case() {
        let mp3 = r#"{"streams":[{}],"format":{"tags":{"title":"เพลงหนึ่ง","artist":"วงสมมติ","album":"ชุดแรก"}}}"#;
        let read = tags(mp3);
        assert_eq!((read.title.as_deref(), read.artist.as_deref(), read.album.as_deref()), (Some("เพลงหนึ่ง"), Some("วงสมมติ"), Some("ชุดแรก")));
        let ogg = r#"{"streams":[{"tags":{"TITLE":"Second","ALBUM_ARTIST":"The Makebelieves","ALBUM":" "}}],"format":{}}"#;
        let read = tags(ogg);
        assert_eq!((read.title.as_deref(), read.artist.as_deref(), read.album), (Some("Second"), Some("The Makebelieves"), None));
        assert_eq!(tags("not json"), Tags::default());
    }

    #[test]
    fn reads_the_length_of_a_track() {
        assert_eq!(length_ms("20.035918\r\n"), Some(20_036));
        assert_eq!(length_ms("N/A"), None);
        assert_eq!(length_ms("0.000000"), None);
    }

    #[test]
    fn finds_the_cover_picture_of_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let track = dir.path().join("01.mp3");
        assert_eq!(folder_cover(&track), None);
        fs::write(dir.path().join("Folder.jpg"), b"x").unwrap();
        assert_eq!(folder_cover(&track), Some(dir.path().join("Folder.jpg")));
        fs::write(dir.path().join("cover.PNG"), b"x").unwrap();
        assert_eq!(folder_cover(&track), Some(dir.path().join("cover.PNG")));
    }
}
