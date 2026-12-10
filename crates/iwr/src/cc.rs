//! Subtitle tracks for `codecast video --cc`: the captions as text the viewer turns on in their
//! player, one track per language inside the MP4 (`mov_text`), nothing drawn in the picture.
//!
//! A recording knows when each cue starts (its `.times`, [`Cue::t`]), not each word. So a cue's
//! text is cut into subtitles of at most two short lines ([`cut`]: at sentence ends, then
//! clauses, then words) and the cue's time is shared between them by length.
//!
//! The text is the script's (English) or a translation that already exists (the author's
//! `translations/<lang>.json`, then the cache), as the player's subtitles: no model runs here.
//! Markdown marks go, code stays as written. ffmpeg reads the tracks as ASS ([`ass`]), whose only
//! markup is `{\…}` and `\N`: code such as `Vec<String>` or `{x}` reaches the track unchanged,
//! where SRT would drop the `<String>`.

use anyhow::Result;
use iwr_core::markdown::{Block, Inline};
use iwr_core::script::{Cue, Script};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// One subtitle: when it shows and hides (seconds in the video), its lines (`\n` between them).
#[derive(Clone, Debug, PartialEq)]
pub struct Sub {
    pub from: f64,
    pub to: f64,
    pub text: String,
}

/// One language's subtitles, of a part or of the whole codecast.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// a code of [`iwr_core::i18n::LANGS`]
    pub lang: String,
    pub subs: Vec<Sub>,
}

/// Width of one line, in half-columns ([`width`]): 42 Latin letters, or 16 CJK characters.
const LINE: usize = 84;

/// Widest subtitle: two lines.
const MAX: usize = 2 * LINE;

/// Every cue's text in `lang`, per part, as plain text: `None` where a cue has none (no
/// translation yet, or nothing to say). `names`: the project's, which the translation keys protect.
pub fn texts(s: &Script, lang: &str, names: &HashSet<String>, dir: &Path) -> Result<Vec<Vec<Option<String>>>> {
    let shown = |say: &str| Some(plain(say)).filter(|t| !t.is_empty());
    if lang == "en" {
        return Ok(s.parts.iter().map(|p| p.cues.iter().map(|c| shown(&c.say)).collect()).collect());
    }
    let pieces = iwr_core::i18n::texts(s, &[], names);
    let known = crate::translate::known(lang, &pieces, Some(dir))?;
    let map: HashMap<String, String> = pieces.into_iter().zip(known).filter_map(|(k, v)| Some((k, v?))).collect();
    let mut t = s.clone();
    iwr_core::i18n::apply(&mut t, &mut [], names, &|x| map.get(x).cloned());
    // a cue left in English has no translation: no subtitle, as in the player
    Ok(s.parts.iter().zip(&t.parts).map(|(src, tr)| src.cues.iter().zip(&tr.cues).map(|(a, b)| if a.say == b.say { None } else { shown(&b.say) }).collect()).collect())
}

/// A part's subtitles: cue `k` (its text `texts[k]`) shows from `pre` + its time to the next
/// cue's time (the end of the recording, `duration`, for the last), cut by [`cut`], its time
/// shared by length. Cues without a time or a text have none.
pub fn part_subs(cues: &[Cue], texts: &[Option<String>], pre: f64, duration: f64) -> Vec<Sub> {
    let mut out = vec![];
    for (k, c) in cues.iter().enumerate() {
        let (Some(t), Some(Some(text))) = (c.t, texts.get(k)) else { continue };
        let end = cues[k + 1..].iter().find_map(|c| c.t).unwrap_or(duration).min(duration);
        if end <= t {
            continue;
        }
        let subs = cut(text);
        let total: usize = subs.iter().map(|s| width(s)).sum::<usize>().max(1);
        let mut done = 0;
        for s in subs {
            let at = |w: usize| pre + t + (end - t) * w as f64 / total as f64;
            let from = at(done);
            done += width(&s);
            out.push(Sub { from, to: at(done), text: lines(&s) });
        }
    }
    out
}

/// A caption as one line of plain text: markdown marks dropped, code spans kept as written
/// (without their backticks); code blocks and tables left out, the picture shows them.
pub fn plain(say: &str) -> String {
    fn blocks(bs: &[Block], out: &mut String) {
        for b in bs {
            match b {
                Block::Para(i) | Block::Heading(_, i) => {
                    inlines(i, out);
                    out.push(' ');
                }
                Block::Quote(bs) | Block::Admonition { blocks: bs, .. } => blocks(bs, out),
                Block::List { items, .. } => items.iter().for_each(|i| blocks(&i.blocks, out)),
                Block::Tabs(tabs) => tabs.iter().for_each(|t| blocks(&t.blocks, out)),
                Block::Code { .. } | Block::Table { .. } | Block::Rule => {}
            }
        }
    }
    fn inlines(is: &[Inline], out: &mut String) {
        for i in is {
            match i {
                // code spans sit in the text between backticks
                Inline::Text(t) => out.extend(t.chars().filter(|&c| c != '`')),
                Inline::Code(t) => out.push_str(t),
                Inline::Strong(k) | Inline::Em(k) | Inline::Strike(k) | Inline::Link { text: k, .. } => inlines(k, out),
                Inline::Image { alt, .. } => out.push_str(alt),
                Inline::Break => out.push(' '),
            }
        }
    }
    let mut out = String::new();
    blocks(&iwr_core::markdown::parse(say), &mut out);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A CJK character: about two and a half Latin letters wide.
fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xA000..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD)
}

/// Width of a text in half-columns: 2 per letter, 5 per CJK character.
fn width(s: &str) -> usize {
    s.chars().map(|c| if wide(c) { 5 } else { 2 }).sum()
}

/// Where a text may be cut, finest last: after a sentence, a clause, a word (or between two CJK
/// characters), any character. The pieces put end to end give the text back.
fn pieces(text: &str, level: usize) -> Vec<&str> {
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = vec![];
    let mut start = 0;
    for (k, &(i, c)) in cs.iter().enumerate() {
        let next = cs.get(k + 1).map(|&(_, n)| n);
        let spaced = next.is_some_and(char::is_whitespace);
        let cut = match level {
            0 => (".!?".contains(c) && spaced) || "。！？".contains(c),
            1 => (",;:".contains(c) && spaced) || "、，；：".contains(c) || ("—–".contains(c) && spaced),
            2 => c.is_whitespace() && !spaced || (wide(c) || next.is_some_and(wide)) && !next.is_some_and(|n| "、。，！？」』）".contains(n)),
            _ => true,
        };
        let end = i + c.len_utf8();
        if cut && end < text.len() {
            out.push(&text[start..end]);
            start = end;
        }
    }
    out.push(&text[start..]);
    out
}

/// A cue's text cut into subtitles of at most two lines ([`MAX`]): at the coarsest places that
/// make it fit, each about as long as the others.
pub fn cut(text: &str) -> Vec<String> {
    let mut out = vec![];
    pack(text, 0, &mut out);
    out
}

fn pack(text: &str, level: usize, out: &mut Vec<String>) {
    let t = text.trim();
    if t.is_empty() {
        return;
    }
    if width(t) <= MAX || level > 3 {
        out.push(t.to_string());
        return;
    }
    let ps = pieces(t, level);
    if ps.len() < 2 {
        return pack(t, level + 1, out);
    }
    // as many subtitles as the text needs, each near the same length
    let n = width(t).div_ceil(MAX);
    let target = width(t) / n;
    let mut cur = String::new();
    for p in ps {
        let w = width(cur.trim());
        if w > 0 && (w + width(p.trim()) + 2 > MAX || w >= target) {
            pack(&std::mem::take(&mut cur), level + 1, out);
        }
        cur.push_str(p);
    }
    pack(&cur, level + 1, out);
}

/// A subtitle on two lines when one is too long: cut at the word (or between CJK characters)
/// that makes them closest in length, a clause end preferred.
fn lines(text: &str) -> String {
    if width(text) <= LINE {
        return text.to_string();
    }
    let mut at = 0;
    let mut best: Option<(i64, usize)> = None;
    for p in pieces(text, 2) {
        at += p.len();
        if at >= text.len() {
            break;
        }
        let (l, r) = (text[..at].trim_end(), text[at..].trim_start());
        let ends_clause = l.ends_with(|c: char| ".!?,;:。、，！？；：".contains(c));
        let score = (width(l) as i64 - width(r) as i64).abs() - if ends_clause { 12 } else { 0 };
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, at));
        }
    }
    match best {
        Some((_, at)) => format!("{}\n{}", text[..at].trim_end(), text[at..].trim_start()),
        None => text.to_string(),
    }
}

/// The subtitles as an ASS file for ffmpeg, for a video `width` × `height`: one `Dialogue` per
/// subtitle, `\N` between its lines. The track keeps the style's font size as it is, in the
/// video's pixels: a twentieth of its height, whatever its size.
pub fn ass(subs: &[Sub], width: u32, height: u32) -> String {
    let mut t = format!("[Script Info]\nScriptType: v4.00+\nPlayResX: {width}\nPlayResY: {height}\n\n[V4+ Styles]\n");
    t.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
    // tx3g keeps the size in one byte
    let size = (height / 20).clamp(8, 255);
    t.push_str(&format!("Style: Default,Sans,{size},&H00FFFFFF,&H00FFFFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,2,{m},{m},{m},1\n\n", m = height / 20));
    t.push_str("[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    t.push_str(&dialogues(subs));
    t
}

/// The `Dialogue` lines of [`ass`].
fn dialogues(subs: &[Sub]) -> String {
    let mut t = String::new();
    for s in subs {
        let (a, b) = (centis(s.from), centis(s.to));
        if b > a {
            t.push_str(&format!("Dialogue: 0,{},{},Default,,0,0,0,,{}\n", ass_time(a), ass_time(b), ass_text(&s.text)));
        }
    }
    t
}

fn centis(t: f64) -> u64 {
    (t.max(0.0) * 100.0).round() as u64
}

/// `h:mm:ss.cc`, ASS's clock.
fn ass_time(cs: u64) -> String {
    format!("{}:{:02}:{:02}.{:02}", cs / 360_000, cs / 6000 % 60, cs / 100 % 60, cs % 100)
}

/// A subtitle's text for an ASS line: `\N` between its lines; code's own `{\` and `\n` (`\N`,
/// `\h`) kept as text, an invisible word joiner after the `{` or `\` so they are not markup.
fn ass_text(text: &str) -> String {
    let mut o = String::with_capacity(text.len());
    let mut cs = text.chars().peekable();
    while let Some(c) = cs.next() {
        let next = cs.peek().copied();
        match c {
            '\n' => o.push_str("\\N"),
            '{' if next == Some('\\') => o.push_str("{\u{2060}"),
            '\\' if matches!(next, Some('n' | 'N' | 'h')) => o.push_str("\\\u{2060}"),
            c => o.push(c),
        }
    }
    o
}

/// A track's language as MP4 tags it (ISO 639-2), `und` for one this does not know.
pub fn iso639_2(code: &str) -> &'static str {
    match code {
        "en" => "eng",
        "ja" => "jpn",
        "fr" => "fra",
        "de" => "deu",
        "es" => "spa",
        "it" => "ita",
        "pt" => "por",
        "sv" => "swe",
        "zh" => "zho",
        "ko" => "kor",
        _ => "und",
    }
}

/// What the tracks say, for a video's `comment` tag: ` cc=en:<hash>,ja:<hash>` (empty without
/// tracks), so a video whose tracks changed gets them again.
pub fn stamp(tracks: &[Track]) -> String {
    if tracks.is_empty() {
        return String::new();
    }
    let each: Vec<String> = tracks.iter().map(|t| format!("{}:{}", t.lang, crate::codecast::text_hash(&dialogues(&t.subs)))).collect();
    format!(" cc={}", each.join(","))
}

/// Make an MP4's subtitle tracks (handler `sbtl`) not enabled, in place, and say how many: ffmpeg
/// enables the first one whatever its disposition, and players show an enabled subtitle track by
/// themselves. Only a flag in the track header changes; the chapter track (`text`) is left alone.
pub fn disable_subtitle_tracks(path: &Path) -> Result<usize> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(path)?;
    let len = f.metadata()?.len();
    let mut pos = 0;
    while pos + 8 <= len {
        let mut h = [0u8; 16];
        f.seek(SeekFrom::Start(pos))?;
        f.read_exact(&mut h[..8])?;
        let mut size = u32::from_be_bytes(h[..4].try_into()?) as u64;
        if size == 1 {
            f.read_exact(&mut h[8..])?;
            size = u64::from_be_bytes(h[8..].try_into()?);
        } else if size == 0 {
            size = len - pos;
        }
        if size < 8 {
            anyhow::bail!("{}: not an MP4 box at {pos}", path.display());
        }
        if &h[4..8] == b"moov" {
            anyhow::ensure!(size <= 256 << 20, "{}: moov box too big", path.display());
            let mut moov = vec![0u8; size as usize];
            f.seek(SeekFrom::Start(pos))?;
            f.read_exact(&mut moov)?;
            let n = disable_in_moov(&mut moov);
            if n > 0 {
                f.seek(SeekFrom::Start(pos))?;
                f.write_all(&moov)?;
            }
            return Ok(n);
        }
        pos += size;
    }
    anyhow::bail!("{}: no moov box", path.display())
}

/// The boxes in `buf[from..to]`: (type, where its content starts, where it ends).
fn boxes(buf: &[u8], from: usize, to: usize) -> Vec<([u8; 4], usize, usize)> {
    let mut out = vec![];
    let mut at = from;
    while at + 8 <= to {
        let mut size = u32::from_be_bytes(buf[at..at + 4].try_into().unwrap()) as usize;
        let mut head = 8;
        if size == 1 && at + 16 <= to {
            size = u64::from_be_bytes(buf[at + 8..at + 16].try_into().unwrap()) as usize;
            head = 16;
        } else if size == 0 {
            size = to - at;
        }
        if size < head || at + size > to {
            break;
        }
        out.push((buf[at + 4..at + 8].try_into().unwrap(), at + head, at + size));
        at += size;
    }
    out
}

/// [`disable_subtitle_tracks`] on a whole `moov` box.
fn disable_in_moov(moov: &mut [u8]) -> usize {
    let mut n = 0;
    for (kind, start, end) in boxes(moov, 8, moov.len()) {
        if &kind != b"trak" {
            continue;
        }
        let parts = boxes(moov, start, end);
        let tkhd = parts.iter().find(|b| &b.0 == b"tkhd").map(|b| b.1);
        let handler = parts.iter().filter(|b| &b.0 == b"mdia").flat_map(|m| boxes(moov, m.1, m.2)).find(|b| &b.0 == b"hdlr").and_then(|h| moov.get(h.1 + 8..h.1 + 12)).map(|t| t.to_vec());
        if let (Some(t), Some(h)) = (tkhd, handler) {
            // flags: three bytes after the version; 1 = enabled
            if h == b"sbtl" && t + 4 <= moov.len() && moov[t + 3] & 1 == 1 {
                moov[t + 3] &= !1;
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text() {
        assert_eq!(plain("The **parser** reads `Vec<String>`, then [main](x.rs).\n\n```rust\nfn x() {}\n```"), "The parser reads Vec<String>, then main.");
        assert_eq!(plain("- one\n- `two`"), "one two");
    }

    #[test]
    fn cuts_at_sentences_then_words() {
        let short = "A short cue.";
        assert_eq!(cut(short), vec![short]);
        let long = "The loader reads every part file of the codecast directory. It joins them into one script, in the order of the index. Then the player plays it, cue by cue, with the recording under it.";
        let subs = cut(long);
        assert!(subs.len() >= 2, "{subs:?}");
        assert!(subs.iter().all(|s| width(s) <= MAX), "{subs:?}");
        assert_eq!(subs.join(" "), long);
        assert!(subs[0].ends_with('.'), "cut at a sentence end: {subs:?}");
        // one long sentence: cut at a clause or a word, never inside one
        let one = "word ".repeat(60);
        let subs = cut(&one);
        assert!(subs.iter().all(|s| width(s) <= MAX && s.split(' ').all(|w| w == "word")), "{subs:?}");
    }

    #[test]
    fn cjk_is_cut_between_characters() {
        let ja = "ローダーはコードキャストのディレクトリにあるすべてのパートファイルを読み込みます。インデックスの順序で一つのスクリプトにまとめます。";
        let subs = cut(ja);
        assert!(subs.len() >= 2 && subs.iter().all(|s| width(s) <= MAX), "{subs:?}");
        assert_eq!(subs.concat(), ja);
        assert_eq!(lines("一二三四五六七八九十一二三四五六七八九十"), "一二三四五六七八九十\n一二三四五六七八九十");
        // never a line that starts with a closing mark
        assert!(!lines("ローダーはすべてのパートファイルを読み込みます、そして一つにまとめます").contains("\n、"));
    }

    #[test]
    fn two_lines() {
        assert_eq!(lines("short"), "short");
        let l = lines("The loader reads every part file of the codecast directory, then joins them");
        assert_eq!(l, "The loader reads every part file of\nthe codecast directory, then joins them");
    }

    #[test]
    fn timed_by_cue_and_length() {
        let cue = |t: Option<f64>| Cue { t, ..Default::default() };
        let cues = [cue(Some(0.0)), cue(Some(2.0)), cue(None), cue(Some(5.0))];
        let texts = [Some("One.".to_string()), Some("Two.".to_string()), Some("Untimed.".to_string()), None];
        let subs = part_subs(&cues, &texts, 3.5, 8.0);
        assert_eq!(subs, vec![Sub { from: 3.5, to: 5.5, text: "One.".into() }, Sub { from: 5.5, to: 8.5, text: "Two.".into() }]);
    }

    #[test]
    fn ass_keeps_code() {
        let a = ass(&[Sub { from: 3.5, to: 3661.25, text: "Vec<String> {x}\nprintln!(\"a\\n\") {\\b1}".into() }], 3840, 2160);
        assert!(a.contains("PlayResY: 2160\n") && a.contains("Style: Default,Sans,108,"), "{a}");
        assert!(a.ends_with("Dialogue: 0,0:00:03.50,1:01:01.25,Default,,0,0,0,,Vec<String> {x}\\Nprintln!(\"a\\\u{2060}n\") {\u{2060}\\b1}\n"), "{a}");
        assert_eq!(stamp(&[]), "");
    }

    #[test]
    fn subtitle_tracks_disabled() {
        // moov { trak { tkhd(flags 3) mdia { hdlr(vide) } } trak { tkhd(flags 3) mdia { hdlr(sbtl) } } }
        fn bx(kind: &[u8], content: &[u8]) -> Vec<u8> {
            let mut b = ((content.len() + 8) as u32).to_be_bytes().to_vec();
            b.extend_from_slice(kind);
            b.extend_from_slice(content);
            b
        }
        let trak = |h: &[u8]| bx(b"trak", &[bx(b"tkhd", &[0, 0, 0, 3, 9, 9]), bx(b"mdia", &bx(b"hdlr", &[&[0u8; 8][..], h, &[0, 0]].concat()))].concat());
        let mut moov = bx(b"moov", &[trak(b"vide"), trak(b"sbtl")].concat());
        let before = moov.clone();
        assert_eq!(disable_in_moov(&mut moov), 1);
        let diff: Vec<usize> = (0..moov.len()).filter(|&i| moov[i] != before[i]).collect();
        assert_eq!(diff.len(), 1);
        assert_eq!((before[diff[0]], moov[diff[0]]), (3, 2));
        assert!(diff[0] > before.len() / 2, "the second track's");
        assert_eq!(disable_in_moov(&mut moov), 0, "already off");
    }
}
