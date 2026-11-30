//! Text anchors: refs that point at code by what it says, not by its line number, so they keep
//! pointing at the same code when lines are added or removed around it.
//!
//! ```text
//! crate::run `parse_all(input)?`            that text, inside `run`
//! crate::run `?` in `parse_all(input)?`     the `?` inside that text
//! crate::run `tasks.push(t)`#2              the second of identical texts
//! src/main.rs `let x` .. `Ok(x) }`          from one text to the end of the other
//! ```
//!
//! The scope before the quote is an item, a module or a file. Spaces only count between two
//! words, so `foo(a, b)` matches `foo(a,b)` and a call split over lines; a quote that starts or
//! ends with a word only matches whole words (`` `tasks` `` is not in `subtasks`). A quote must
//! match once in its scope: when the same text is there several times, `#n` after the quote says
//! which one (`#1` the first, `#2` the second, … in the order of the file), else the ref does not
//! resolve and [`crate::script::check`] says where the copies are. A text holding a backtick is
//! quoted with two: ``` ``a`b`` ```.
//!
//! `!` glows the innermost block holding the text (a quote on a `//` comment glows the statement
//! under it), `=` underlines the text itself. The functions at the end write such anchors for a
//! block, a span or lines ([`for_block`], [`for_text`], [`for_lines`]): the brief prints them and
//! `codecast check --fix` puts them in place of line and block numbers ([`by_text`]).

use crate::model::*;
use crate::script::Resolved;

/// One quoted text, and which of its matches when there are several (`#2`: the second).
#[derive(Debug, Clone, PartialEq)]
pub struct Quote {
    pub text: String,
    pub nth: Option<usize>,
}

/// What follows the scope of a ref.
#[derive(Debug, Clone, PartialEq)]
pub enum Anchor {
    /// `` `text` ``
    One(Quote),
    /// `` `?` in `parse(x)?` ``: the first text, looked for inside the second
    In(Quote, Quote),
    /// `` `start` .. `end` ``: from the first text to the end of the second (looked for from the
    /// first one on)
    Range(Quote, Quote),
}

/// Split a ref into its scope and its anchor: `crate::run `x`#2` gives `crate::run` and the
/// second match of `x`. A ref without a backtick has no anchor.
pub fn split(r: &str) -> Result<(&str, Option<Anchor>), String> {
    let Some(i) = r.find('`') else { return Ok((r.trim(), None)) };
    let scope = r[..i].trim();
    if scope.is_empty() {
        return Err(format!("{}: write the item or file the text is in before the quote (crate::run `…`)", r.trim()));
    }
    Ok((scope, Some(parse(&r[i..])?)))
}

/// Read an anchor: one quote, or two joined by `in` or `..`.
pub fn parse(s: &str) -> Result<Anchor, String> {
    let (a, rest) = read_quote(s)?;
    let rest = rest.trim_start();
    if rest.is_empty() {
        return Ok(Anchor::One(a));
    }
    let (range, rest) = if let Some(r) = rest.strip_prefix("..") {
        (true, r)
    } else if let Some(r) = rest.strip_prefix("in").filter(|r| r.starts_with(|c: char| c.is_whitespace() || c == '`')) {
        (false, r)
    } else {
        return Err(format!("`{}` after a quote: only #2, in `…` or .. `…` may follow it", rest));
    };
    let (b, rest) = read_quote(rest)?;
    if !rest.trim().is_empty() {
        return Err(format!("`{}` after the second quote", rest.trim()));
    }
    Ok(if range { Anchor::Range(a, b) } else { Anchor::In(a, b) })
}

/// Length of the backtick run at the start of `s`.
fn ticks(s: &str) -> usize {
    s.len() - s.trim_start_matches('`').len()
}

/// Where the quote at the start of `s` closes: (start of the closing run, its length), or `None`
/// when it does not close. The closing run has as many backticks as the opening one.
fn closing(s: &str) -> Option<(usize, usize)> {
    let n = ticks(s);
    let body = &s[n..];
    let mut from = 0;
    loop {
        let at = from + body[from..].find('`')?;
        let run = ticks(&body[at..]);
        if run == n {
            return Some((n + at, n));
        }
        from = at + run;
    }
}

/// One `` `text` `` and its `#n` at the start of `s`, and what is after it.
fn read_quote(s: &str) -> Result<(Quote, &str), String> {
    let s = s.trim_start();
    let n = ticks(s);
    if n == 0 {
        return Err(format!("expected a quoted text at `{}`", s));
    }
    let (end, run) = closing(s).ok_or_else(|| format!("unclosed quote {}", s))?;
    let mut text = &s[n..end];
    // ``` `` `x` `` ```: the spaces inside a longer fence are not part of the text
    if n > 1 && text.len() >= 2 && text.starts_with(' ') && text.ends_with(' ') {
        text = &text[1..text.len() - 1];
    }
    let mut rest = &s[end + run..];
    let mut nth = None;
    if let Some(r) = rest.strip_prefix('#') {
        let digits = r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let k: usize = r[..digits].parse().map_err(|_| "# after a quote takes a number: #1, #2, …".to_string())?;
        if k == 0 {
            return Err("#0: matches count from #1".into());
        }
        nth = Some(k);
        rest = &r[digits..];
    }
    if text.trim().is_empty() {
        return Err("empty quote".into());
    }
    Ok((Quote { text: text.to_string(), nth }, rest))
}

/// Write `text` as a quote (with a longer fence when it holds backticks), with `#n` when given.
pub fn quote(text: &str, nth: Option<usize>) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let q = if longest == 0 {
        format!("`{}`", text)
    } else {
        let fence = "`".repeat(longest + 1);
        format!("{fence} {text} {fence}")
    };
    match nth {
        Some(n) => format!("{q}#{n}"),
        None => q,
    }
}

/// Split the refs of a `!` line on spaces, keeping each quote (with its `#n`, `in` and `..`)
/// with the ref before it: `a `x y` b` gives `a `x y`` and `b`. A quote right after another
/// one is a ref of its own in the same scope: `a `x` `y`` gives `a `x`` and `a `y``.
pub fn split_refs(line: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum Last {
        Start,
        Word,
        Quote,
        Join,
    }
    let mut out: Vec<String> = Vec::new();
    let mut last = Last::Start;
    let mut s = line.trim_start();
    while !s.is_empty() {
        let tok = if s.starts_with('`') {
            let end = match closing(s) {
                Some((at, run)) => {
                    let rest = &s[at + run..];
                    let nth = rest.strip_prefix('#').map(|r| 1 + r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len()).unwrap_or(0);
                    at + run + nth
                }
                None => s.len(),
            };
            let tok = &s[..end];
            match (out.last_mut(), &last) {
                (Some(prev), Last::Quote) => {
                    let scope = prev[..prev.find('`').unwrap_or(prev.len())].trim().to_string();
                    out.push(format!("{} {}", scope, tok));
                }
                (Some(prev), Last::Word | Last::Join) => {
                    prev.push(' ');
                    prev.push_str(tok);
                }
                _ => out.push(tok.to_string()),
            }
            last = Last::Quote;
            tok
        } else {
            let end = s.find(|c: char| c.is_whitespace() || c == '`').unwrap_or(s.len());
            let w = &s[..end];
            match out.last_mut() {
                Some(prev) if last == Last::Quote && (w == "in" || w == "..") => {
                    prev.push(' ');
                    prev.push_str(w);
                    last = Last::Join;
                }
                _ => {
                    out.push(w.to_string());
                    last = Last::Word;
                }
            }
            w
        };
        s = s[tok.len()..].trim_start();
    }
    out
}

/// Write refs as one `!` line, [`split_refs`] backwards: a quote in the same scope as the ref
/// before it is written without its scope (`a `x` `y``).
pub fn join_refs(refs: &[String]) -> String {
    let mut out = String::new();
    let mut prev: Option<&str> = None;
    for r in refs {
        let q = r.find('`');
        let scope = q.map(|i| r[..i].trim()).filter(|s| !s.is_empty());
        if !out.is_empty() {
            out.push(' ');
        }
        match (q, scope) {
            (Some(i), Some(sc)) if prev == Some(sc) => out.push_str(&r[i..]),
            _ => out.push_str(r),
        }
        prev = scope;
    }
    out
}

// ------------------------------------------------------------------ matching

/// A scope's text as matching sees it: spaces dropped, but one kept between two words, and the
/// place of each char kept (line, column; 1-based, in chars).
#[derive(Default)]
struct Folded {
    chars: Vec<char>,
    at: Vec<(usize, usize)>,
    /// the lines as written, by number, to quote one in a message
    lines: Vec<(usize, String)>,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Fold numbered lines (a line break is a space).
fn fold<'a>(lines: impl Iterator<Item = (usize, &'a str)>) -> Folded {
    let mut f = Folded::default();
    let mut gap: Option<(usize, usize)> = None;
    for (ln, text) in lines {
        f.lines.push((ln, text.to_string()));
        let mut col = 0;
        for c in text.chars() {
            col += 1;
            if c.is_whitespace() {
                gap.get_or_insert((ln, col));
                continue;
            }
            if let Some(g) = gap.take() {
                if f.chars.last().is_some_and(|p| is_word(*p)) && is_word(c) {
                    f.chars.push(' ');
                    f.at.push(g);
                }
            }
            f.chars.push(c);
            f.at.push((ln, col));
        }
        gap.get_or_insert((ln, col + 1));
    }
    f
}

/// A quote's text, folded.
fn folded(text: &str) -> Vec<char> {
    fold(std::iter::once((1, text))).chars
}

/// Lines `first..=last` of a file, folded.
fn fold_lines(file: &SourceFile, first: usize, last: usize) -> Folded {
    let first = first.max(1);
    fold(file.content.lines().enumerate().map(|(i, l)| (i + 1, l)).skip(first - 1).take((last + 1).saturating_sub(first)))
}

/// Starts of the matches of `needle` in `f.chars[from..to]`, left to right, not overlapping; a
/// needle that starts or ends with a word only matches whole words.
fn hits(f: &Folded, needle: &[char], from: usize, to: usize) -> Vec<usize> {
    let n = needle.len();
    let mut v = Vec::new();
    let mut i = from;
    while n > 0 && i + n <= to {
        let ok = f.chars[i..i + n] == *needle && !(is_word(needle[0]) && i > 0 && is_word(f.chars[i - 1])) && !(is_word(needle[n - 1]) && i + n < f.chars.len() && is_word(f.chars[i + n]));
        if ok {
            v.push(i);
            i += n;
        } else {
            i += 1;
        }
    }
    v
}

/// The match of `q` in `f.chars[from..to]`: the only one, or its `#n`. `within` names the scope
/// in errors.
fn pick(f: &Folded, q: &Quote, from: usize, to: usize, within: &str) -> Result<(usize, usize, usize), String> {
    let needle = folded(&q.text);
    let found = hits(f, &needle, from, to);
    let lines = || found.iter().map(|h| f.at[*h].0.to_string()).collect::<Vec<_>>().join(", ");
    let i = match (q.nth, found.len()) {
        (_, 0) => {
            let hint = closest(f, &needle, from, to).map(|(ln, t)| format!(" (closest: line {}, {})", ln, quote(&t, None))).unwrap_or_default();
            return Err(format!("`{}` is not in {}{}", q.text, within, hint));
        }
        (None, 1) => 0,
        (None, n) => return Err(format!("`{}` is in {} {} times (lines {}): add #1 to #{} after the quote to say which, or quote more of it", q.text, within, n, lines(), n)),
        (Some(k), n) if k <= n => k - 1,
        (Some(k), n) => return Err(format!("`{}`#{}: {} has it only {} time(s) (lines {})", q.text, k, within, n, lines())),
    };
    Ok((found[i], found[i] + needle.len(), found.len()))
}

/// The line of `f.chars[from..to]` most like `needle` (by shared pairs of chars), when it is
/// alike enough to be worth naming: its number and its text.
fn closest(f: &Folded, needle: &[char], from: usize, to: usize) -> Option<(usize, String)> {
    fn pairs(c: &[char]) -> Vec<(char, char)> {
        let mut v: Vec<(char, char)> = c.windows(2).map(|w| (w[0], w[1])).collect();
        v.sort();
        v
    }
    let want = pairs(needle);
    if want.len() < 3 {
        return None;
    }
    let mut best: Option<(f64, usize, String)> = None;
    let mut i = from;
    while i < to {
        let ln = f.at[i].0;
        let j = (i..to).find(|&k| f.at[k].0 != ln).unwrap_or(to);
        let have = pairs(&f.chars[i..j]);
        // Dice coefficient on sorted pairs
        let (mut a, mut b, mut common) = (0, 0, 0);
        while a < want.len() && b < have.len() {
            match want[a].cmp(&have[b]) {
                std::cmp::Ordering::Equal => {
                    common += 1;
                    a += 1;
                    b += 1;
                }
                std::cmp::Ordering::Less => a += 1,
                std::cmp::Ordering::Greater => b += 1,
            }
        }
        let score = 2.0 * common as f64 / (want.len() + have.len()) as f64;
        if best.as_ref().is_none_or(|(s, ..)| score > *s) {
            let written = f.lines.iter().find(|(n, _)| *n == ln).map(|(_, t)| cut(t.trim(), 80)).unwrap_or_default();
            best = Some((score, ln, written));
        }
        i = j;
    }
    best.filter(|(s, ..)| *s >= 0.5).map(|(_, ln, t)| (ln, t))
}

/// Where an anchor points: the text itself (`=` underlines it), what `!` glows, and the function
/// it is in.
pub(crate) struct Found {
    pub exact: Span,
    pub glow: Span,
    pub item: Option<ItemId>,
    /// how many copies of each quote there are where it is looked for
    pub copies: Vec<usize>,
}

/// Find an anchor in the item, module or file `scope` resolved to; `name` is how the ref wrote it.
pub(crate) fn locate(p: &Project, scope: &Resolved, name: &str, a: &Anchor) -> Result<Found, String> {
    let file = p.file(scope.span.file);
    if !file.text {
        return Err(format!("{} is not a text file", file.path));
    }
    let f = fold_lines(file, scope.span.line_start, scope.span.line_end);
    let all = f.chars.len();
    let (s, e, copies) = match a {
        Anchor::One(q) => {
            let (s, e, n) = pick(&f, q, 0, all, name)?;
            (s, e, vec![n])
        }
        Anchor::In(q, outer) => {
            let (os, oe, on) = pick(&f, outer, 0, all, name)?;
            let (s, e, n) = pick(&f, q, os, oe, &format!("`{}`", outer.text))?;
            (s, e, vec![n, on])
        }
        Anchor::Range(a, b) => {
            let (s, _, an) = pick(&f, a, 0, all, name)?;
            let (_, e, bn) = pick(&f, b, s, all, &format!("{} from `{}` on", name, a.text))?;
            (s, e, vec![an, bn])
        }
    };
    let ((l1, c1), (l2, c2)) = (f.at[s], f.at[e - 1]);
    let exact = Span { file: file.id, line_start: l1, col_start: c1, line_end: l2, col_end: c2 };
    let lines = Span { col_start: 1, col_end: 1, ..exact };
    let item = innermost_fn(p, &exact).or(scope.item);
    let glow = match a {
        Anchor::Range(..) => lines,
        _ => item.and_then(|i| p.item(i).fn_info()).and_then(|fi| fi.blocks.as_ref()).and_then(|root| block_for(root, &exact, file)).unwrap_or(lines),
    };
    Ok(Found { exact, glow, item, copies })
}

/// How many copies of each quote of ref `r` there are where it is looked for (its scope, the
/// text it is `in`, a range's start on). A `#n` picks the same code in two versions of a project
/// only while these counts are the same: a copy added above shifts it.
pub fn copies(p: &Project, r: &str) -> Option<Vec<usize>> {
    let (scope, a) = split(r).ok()?;
    let base = crate::script::resolve(p, scope)?;
    Some(locate(p, &base, scope, &a?).ok()?.copies)
}

/// The innermost function or method whose lines hold `span`.
fn innermost_fn(p: &Project, span: &Span) -> Option<ItemId> {
    p.items.iter().filter(|i| i.is_callable() && i.span.contains_lines(span)).min_by_key(|i| i.span.line_end - i.span.line_start).map(|i| i.id)
}

/// Does block span `b` hold text span `x`? (A block ends before its `col_end`, a text on its own.)
fn holds(b: &Span, x: &Span) -> bool {
    (b.line_start, b.col_start) <= (x.line_start, x.col_start) && (x.line_end, x.col_end + 1) <= (b.line_end, b.col_end)
}

/// Is this line a comment of its language?
fn is_comment(file: &SourceFile, line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("//") || (t.starts_with('#') && !matches!(file.lang, Some(SourceLang::Rust | SourceLang::C | SourceLang::Cpp)))
}

/// The block `!` glows for a text: the innermost one holding it, or for a text on comment lines
/// the outermost one starting on the code line under them. Never the function's own block.
fn block_for(root: &Block, exact: &Span, file: &SourceFile) -> Option<Span> {
    let lines: Vec<&str> = file.content.lines().collect();
    let line = |n: usize| lines.get(n.wrapping_sub(1)).copied().unwrap_or("");
    if (exact.line_start..=exact.line_end).all(|n| is_comment(file, line(n))) {
        let mut n = exact.line_end + 1;
        while n <= lines.len() && (line(n).trim().is_empty() || is_comment(file, line(n))) {
            n += 1;
        }
        return starting(root, n);
    }
    let d = deepest(root, exact);
    if d.is_some_and(|s| (s.line_start, s.col_start) == (exact.line_start, exact.col_start)) {
        return d;
    }
    let e = past_else(file, exact);
    if e != *exact {
        deepest(root, &e).or(d)
    } else {
        d
    }
}

/// The smallest block under `b` holding `x`. Siblings may overlap (an `if` spans the `else`
/// that follows it), so every one holding `x` is looked into.
fn deepest(b: &Block, x: &Span) -> Option<Span> {
    b.children.iter().filter(|c| holds(&c.span, x)).map(|c| deepest(c, x).unwrap_or(c.span)).min_by_key(|s| (s.line_end - s.line_start, s.col_end as isize - s.col_start as isize))
}

/// `else` comes before the block it opens: a text starting with it is looked for from the word
/// after it (`else if x` is the `if x`), and `else` alone stands for the block's first char.
fn past_else(file: &SourceFile, x: &Span) -> Span {
    let text = text_between(file, (x.line_start, x.col_start), (x.line_end, x.col_end));
    let Some(rest) = text.strip_prefix("else").filter(|r| !r.starts_with(|c: char| is_word(c))) else { return *x };
    let next = first_char(file, (x.line_start, x.col_start + 4));
    if (next.0, next.1) > (x.line_end, x.col_end) || rest.trim().is_empty() {
        Span { file: x.file, line_start: next.0, col_start: next.1, line_end: next.0, col_end: next.1 }
    } else {
        Span { line_start: next.0, col_start: next.1, ..*x }
    }
}

/// The outermost block under `b` that starts on line `ln`.
fn starting(b: &Block, ln: usize) -> Option<Span> {
    b.children.iter().find(|c| c.span.line_start == ln).map(|c| c.span).or_else(|| b.children.iter().filter(|c| c.span.contains_line(ln)).find_map(|c| starting(c, ln)))
}

// ------------------------------------------------------------------ writing anchors

/// The text of a file from `(l1, c1)` to `(l2, c2)` (columns in chars, both included), clamped
/// to the lines.
fn text_between(file: &SourceFile, (l1, c1): (usize, usize), (l2, c2): (usize, usize)) -> String {
    let mut out = String::new();
    for (i, line) in file.content.lines().enumerate().map(|(i, l)| (i + 1, l)).skip(l1.saturating_sub(1)).take((l2 + 1).saturating_sub(l1)) {
        let from = if i == l1 { c1.saturating_sub(1) } else { 0 };
        let to = if i == l2 { c2 } else { usize::MAX };
        out.extend(line.chars().skip(from).take(to.saturating_sub(from)));
        if i != l2 {
            out.push('\n');
        }
    }
    out
}

/// One line of a file, trimmed.
fn line_text(file: &SourceFile, ln: usize) -> &str {
    file.content.lines().nth(ln.saturating_sub(1)).unwrap_or("").trim()
}

/// Up to `max` chars of `s`, cut between two tokens (not inside a word).
fn cut(s: &str, max: usize) -> String {
    let c: Vec<char> = s.chars().collect();
    if c.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 1 && is_word(c[end - 1]) && is_word(c[end]) {
        end -= 1;
    }
    c[..end].iter().collect::<String>().trim_end().to_string()
}

/// How a generated anchor names its scope: the item's path when that path finds this item, else
/// its file. Gives the name and the lines it covers.
fn scope_of(p: &Project, item: Option<ItemId>, file: FileId) -> (String, Span) {
    if let Some(it) = item.map(|i| p.item(i)) {
        if crate::script::resolve(p, &it.path).and_then(|r| r.item) == Some(it.id) && it.span.file == file {
            return (it.path.clone(), it.span);
        }
    }
    let f = p.file(file);
    (f.path.clone(), Span { file, line_start: 1, col_start: 1, line_end: f.content.lines().count().max(1), col_end: 1 })
}

/// A quote of `text` in `f.chars[from..to]` that picks the match starting at `at` (line,
/// column): `#n` is added when the text is there more than once.
fn quote_at(f: &Folded, text: &str, at: (usize, usize), from: usize, to: usize) -> Option<Picked> {
    let needle = folded(text);
    let found = hits(f, &needle, from, to);
    let k = found.iter().position(|h| f.at[*h] == at)?;
    let nth = (found.len() > 1).then_some(k + 1);
    Some(Picked { quote: quote(text.trim(), nth), numbered: nth.is_some(), start: found[k], end: found[k] + needle.len() })
}

/// A quote [`quote_at`] wrote, whether it needed a `#n`, and where its match is (folded indexes).
struct Picked {
    quote: String,
    numbered: bool,
    start: usize,
    end: usize,
}

/// The quotes that pick `text` starting at `at` in `f`, best first: the text alone when it is
/// unique, else inside its line (copies are counted on one line rather than in a whole
/// function, which moves less), else with `#n` in the whole scope. `in_line` allows the line form.
fn quotes(file: &SourceFile, f: &Folded, text: &str, at: (usize, usize), in_line: bool) -> Vec<String> {
    let all = f.chars.len();
    let mut cands: Vec<(usize, String)> = Vec::new();
    if let Some(p) = quote_at(f, text, at, 0, all) {
        cands.push((if p.numbered { 3 } else { 0 }, p.quote));
    }
    let line = line_text(file, at.0);
    // a line that only adds a `{` or a `;` to the text tells nothing more
    if in_line && line.replacen(text.trim(), "", 1).chars().any(is_word) {
        let line = cut(line, 100);
        if let Some(l) = quote_at(f, &line, first_char(file, (at.0, 1)), 0, all) {
            if let Some(p) = quote_at(f, text, at, l.start, l.end) {
                cands.push(([1, 2, 4][p.numbered as usize + l.numbered as usize], format!("{} in {}", p.quote, l.quote)));
            }
        }
    }
    cands.sort();
    cands.into_iter().map(|(_, q)| q).collect()
}

/// Where the first char that is not a space sits from `(l, c)` on.
fn first_char(file: &SourceFile, (l, c): (usize, usize)) -> (usize, usize) {
    for (i, line) in file.content.lines().enumerate().map(|(i, l)| (i + 1, l)).skip(l.saturating_sub(1)) {
        let from = if i == l { c.saturating_sub(1) } else { 0 };
        if let Some(k) = line.chars().skip(from).position(|ch| !ch.is_whitespace()) {
            return (i, from + k + 1);
        }
    }
    (l, c)
}

/// A ref that glows block `b` of function `item` by its text: `crate::run `if tasks.is_empty()``.
pub fn for_block(p: &Project, item: ItemId, b: &Block) -> Option<String> {
    let file = p.file(b.span.file);
    let (scope, sspan) = scope_of(p, Some(item), file.id);
    let f = fold_lines(file, sspan.line_start, sspan.line_end);
    let mut start = first_char(file, (b.span.line_start, b.span.col_start));
    // an `else` block starts at its `{`: quote the `else` before it
    let before: String = file.content.lines().nth(start.0 - 1).unwrap_or("").chars().take(start.1 - 1).collect();
    let before = before.trim_end();
    if b.kind == BlockKind::Else && before.ends_with("else") && !before[..before.len() - 4].ends_with(is_word) {
        start = (start.0, before.chars().count() - 3);
    }
    // its first line (the head of an `if`, a `for`, a `match`), then all of it when that is short
    let end_first = if b.span.line_end == start.0 { b.span.col_end.saturating_sub(1) } else { usize::MAX };
    let head = text_between(file, start, (start.0, end_first));
    let head = cut(head.trim().trim_end_matches('{').trim_end(), 60);
    let whole = text_between(file, start, (b.span.line_end, b.span.col_end.saturating_sub(1)));
    let whole = whole.split_whitespace().collect::<Vec<_>>().join(" ");
    let cands = [Some((head, true)), (whole.chars().count() <= 120).then_some((whole, b.span.line_start == b.span.line_end))];
    cands.into_iter().flatten().filter(|(t, _)| !t.is_empty()).find_map(|(t, in_line)| {
        quotes(file, &f, &t, start, in_line).into_iter().map(|q| format!("{} {}", scope, q)).find(|r| crate::script::resolve(p, r).is_some_and(|x| x.span == b.span))
    })
}

/// A ref that underlines `span` by its text: `` crate::run `?` in `let tasks = parse(input)?;` ``
/// when the `?` alone is not unique.
pub fn for_text(p: &Project, span: Span) -> Option<String> {
    let file = p.file(span.file);
    let start = first_char(file, (span.line_start, span.col_start));
    let text = text_between(file, start, (span.line_end, span.col_end));
    let text = text.trim_end();
    if text.is_empty() || start.0 > span.line_end {
        return None;
    }
    let item = innermost_fn(p, &span).or_else(|| p.items.iter().filter(|i| i.span.contains_lines(&span) && i.span.file == span.file).min_by_key(|i| i.span.line_end - i.span.line_start).map(|i| i.id));
    let (scope, sspan) = scope_of(p, item, file.id);
    let f = fold_lines(file, sspan.line_start, sspan.line_end);
    let same = |r: &str| crate::script::resolve(p, r).and_then(|x| x.mark).is_some_and(|m| (m.line_start, m.col_start) == start && m.line_end == span.line_end);
    quotes(file, &f, text, start, start.0 == span.line_end).into_iter().map(|q| format!("{} {}", scope, q)).find(|r| same(r))
}

/// A ref that glows lines `l1..=l2` of a file: the block spanning exactly them, else a range from
/// the first line to the last.
pub fn for_lines(p: &Project, file: FileId, l1: usize, l2: usize) -> Option<String> {
    let span = Span { file, line_start: l1, col_start: 1, line_end: l2, col_end: 1 };
    let item = innermost_fn(p, &span);
    if let Some((id, root)) = item.and_then(|i| p.item(i).fn_info().and_then(|f| f.blocks.as_ref()).map(|b| (i, b))) {
        fn find(b: &Block, l1: usize, l2: usize) -> Option<&Block> {
            b.children.iter().find(|c| c.span.line_start == l1 && c.span.line_end == l2).or_else(|| b.children.iter().find_map(|c| find(c, l1, l2)))
        }
        if let Some(r) = find(root, l1, l2).and_then(|b| for_block(p, id, b)) {
            return Some(r);
        }
    }
    let f_ = p.file(file);
    let (scope, sspan) = scope_of(p, item, file);
    let f = fold_lines(f_, sspan.line_start, sspan.line_end);
    let all = f.chars.len();
    let same = |r: &str| crate::script::resolve(p, r).is_some_and(|x| x.span.line_start == l1 && x.span.line_end == l2);
    let first = first_char(f_, (l1, 1));
    let head = cut(line_text(f_, l1), 60);
    let Picked { quote: qa, start: s, .. } = quote_at(&f, &head, first, 0, all)?;
    if l1 == l2 {
        let r = format!("{} {}", scope, qa);
        if same(&r) {
            return Some(r);
        }
    }
    // the last line, with the ones above it while it holds no word (a lone `}`)
    let mut from = l2;
    let mut tail = line_text(f_, l2).to_string();
    while !tail.chars().any(is_word) && from > l1 {
        from -= 1;
        tail = format!("{} {}", line_text(f_, from), tail).trim().to_string();
    }
    let tail_at = first_char(f_, (from, 1));
    let qb = quote_at(&f, &tail, tail_at, s, all)?.quote;
    let r = format!("{} {} .. {}", scope, qa, qb);
    same(&r).then_some(r)
}

/// Is `r` a ref by number: lines (`src/main.rs:49-52`), columns (`src/main.rs:49:5-9`) or a block
/// (`crate::run/b5`)? It points at whatever sits there after an edit.
pub fn is_numeric(r: &str) -> bool {
    let r = r.trim();
    if r.contains('`') {
        return false;
    }
    let num = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let range = |s: &str| s.split_once('-').map_or(num(s), |(a, b)| num(a) && num(b));
    if let Some((_, b)) = r.rsplit_once("/b") {
        if num(b) {
            return true;
        }
    }
    match r.split_once(':') {
        Some((file, rest)) if !file.is_empty() && !file.contains("::") && !rest.starts_with(':') => {
            let mut parts = rest.split(':');
            parts.next().is_some_and(range) && parts.next().is_none_or(range) && parts.next().is_none()
        }
        _ => false,
    }
}

/// The same place as numeric ref `r`, written with text ([`for_block`], [`for_text`] or
/// [`for_lines`]); `None` when `r` does not resolve or no text finds it back.
pub fn by_text(p: &Project, r: &str) -> Option<String> {
    let res = crate::script::resolve(p, r)?;
    if let Some((path, b)) = r.trim().rsplit_once("/b").filter(|(_, b)| b.chars().all(|c| c.is_ascii_digit())) {
        let id: usize = b.parse().ok()?;
        let item = crate::script::resolve(p, path)?.item?;
        fn find(b: &Block, id: usize) -> Option<&Block> {
            if b.id == id {
                return Some(b);
            }
            b.children.iter().find_map(|c| find(c, id))
        }
        let blk = find(p.item(item).fn_info()?.blocks.as_ref()?, id)?;
        return for_block(p, item, blk);
    }
    let s = res.span;
    if s.col_end > 1 {
        for_text(p, s)
    } else {
        for_lines(p, s.file, s.line_start, s.line_end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_quotes() {
        assert_eq!(split("crate::run").unwrap(), ("crate::run", None));
        let (s, a) = split("crate::run `a b`#2").unwrap();
        assert_eq!(s, "crate::run");
        assert_eq!(a, Some(Anchor::One(Quote { text: "a b".into(), nth: Some(2) })));
        let (_, a) = split("x `?` in `f(a)?`").unwrap();
        assert_eq!(a, Some(Anchor::In(Quote { text: "?".into(), nth: None }, Quote { text: "f(a)?".into(), nth: None })));
        let (_, a) = split("x `a`..`b`#3").unwrap();
        assert_eq!(a, Some(Anchor::Range(Quote { text: "a".into(), nth: None }, Quote { text: "b".into(), nth: Some(3) })));
        let (_, a) = split("x `` a`b ``").unwrap();
        assert_eq!(a, Some(Anchor::One(Quote { text: "a`b".into(), nth: None })));
        assert!(split("`a`").is_err());
        assert!(split("x `a").is_err());
        assert!(split("x `a`#0").is_err());
        assert!(split("x `a` b").is_err());
        assert_eq!(quote("a`b", Some(2)), "`` a`b ``#2");
    }

    #[test]
    fn splits_a_glow_line() {
        assert_eq!(split_refs("a `x y`#2 b c `p` in `q r` d `s`..`t`"), vec!["a `x y`#2", "b", "c `p` in `q r`", "d `s` .. `t`"]);
        assert_eq!(split_refs("node1 node2"), vec!["node1", "node2"]);
        let refs = split_refs("a `x` `y`#2 in `z` b `w`");
        assert_eq!(refs, vec!["a `x`", "a `y`#2 in `z`", "b `w`"]);
        assert_eq!(join_refs(&refs), "a `x` `y`#2 in `z` b `w`");
    }

    #[test]
    fn numeric_refs() {
        for r in ["src/main.rs:49", "src/main.rs:49-52", "src/main.rs:49:5-9", "crate::run/b5", "infra/main.tf:2"] {
            assert!(is_numeric(r), "{r}");
        }
        for r in ["crate::run", "src/main.rs", "crate::run `x`", "\"user\":", "user:", "plan", "crate::run/build"] {
            assert!(!is_numeric(r), "{r}");
        }
    }

    #[test]
    fn folds_spaces_between_words_only() {
        let f = fold([(1, "  foo( a,"), (2, "   b ) let  x")].into_iter());
        assert_eq!(f.chars.iter().collect::<String>(), "foo(a,b)let x");
        assert_eq!(f.at[0], (1, 3));
        assert_eq!(hits(&f, &folded("foo(a, b)"), 0, f.chars.len()), vec![0]);
        // whole words: `et` is inside `let`
        assert!(hits(&f, &folded("et"), 0, f.chars.len()).is_empty());
    }
}
