//! SubRip text, as much of it as ffmpeg writes.

#[derive(Clone, PartialEq, Debug)]
pub struct Cue {
    pub start_ms: u64,
    pub end_ms: u64,
    pub text: String,
}

fn time(text: &str) -> Option<u64> {
    let (clock, ms) = text.trim().split_once([',', '.'])?;
    let mut total = 0;
    for part in clock.split(':') {
        total = total * 60 + part.parse::<u64>().ok()?;
    }
    Some(total * 1000 + ms.get(..3)?.parse::<u64>().ok()?)
}

pub fn parse(text: &str) -> Vec<Cue> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    text.split("\n\n")
        .filter_map(|block| {
            let mut lines = block.lines().skip_while(|l| !l.contains("-->"));
            let (start, end) = lines.next()?.split_once("-->")?;
            let body = lines.collect::<Vec<_>>().join("\n").trim().to_string();
            // ASS positions can follow the end time
            let end = end.split_whitespace().next()?;
            (!body.is_empty()).then_some(Cue { start_ms: time(start)?, end_ms: time(end)?, text: body })
        })
        .collect()
}

/// The lines whisper prints as it goes: "[00:00:00.000 --> 00:00:02.840]   words". Noises it names are left out.
pub fn parse_live(text: &str) -> Vec<Cue> {
    text.lines()
        .filter_map(|line| {
            let (times, words) = line.trim().strip_prefix('[')?.split_once(']')?;
            let (start, end) = times.split_once("-->")?;
            let words = words.trim();
            let noise = (words.starts_with('[') && words.ends_with(']')) || (words.starts_with('(') && words.ends_with(')'));
            (!words.is_empty() && !noise).then_some(Cue { start_ms: time(start)?, end_ms: time(end)?, text: words.into() })
        })
        .collect()
}

fn stamp(ms: u64) -> String {
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

pub fn write(cues: &[Cue]) -> String {
    cues.iter()
        .enumerate()
        .map(|(n, cue)| {
            let text = cue.text.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n");
            format!("{}\n{} --> {}\n{text}\n\n", n + 1, stamp(cue.start_ms), stamp(cue.end_ms))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes_whatever_the_line_ends() {
        let text = "\u{feff}1\r\n00:00:01,000 --> 00:00:02,500\r\nHello\r\nthere\r\n\r\n2\r\n01:02:03,004 --> 01:02:04,000\r\nสวัสดี\r\n";
        let cues = parse(text);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0], Cue { start_ms: 1000, end_ms: 2500, text: "Hello\nthere".into() });
        assert_eq!(cues[1].start_ms, 3_723_004);
        assert_eq!(parse(&write(&cues)), cues);
    }

    #[test]
    fn reads_what_whisper_prints() {
        let cues = parse_live("\n[00:00:01.500 --> 00:00:02.000]   Hello.\n[00:00:02.000 --> 00:00:03.000]  [BLANK_AUDIO]\nnoise\n");
        assert_eq!(cues, [Cue { start_ms: 1500, end_ms: 2000, text: "Hello.".into() }]);
    }

    #[test]
    fn a_blank_line_inside_a_text_does_not_split_it_and_junk_is_skipped() {
        let cue = Cue { start_ms: 0, end_ms: 1, text: "a\n\nb".into() };
        assert_eq!(parse(&write(&[cue]))[0].text, "a\nb");
        assert!(parse("nothing here").is_empty());
    }
}
