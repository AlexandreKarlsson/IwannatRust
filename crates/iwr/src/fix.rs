//! `codecast check --fix`: give the refs a codecast writes by line or block number
//! (`src/main.rs:49:5-9`, `crate::run/b5`) as the text they point at
//! (`` crate::run `?` in `parse(input)?` ``, see `iwr_core::anchor`).
//!
//! A ref by number may already point at other code: lines were added since it was written. So
//! each one is read in the project as it was when its line was written (`git blame` gives the
//! commit, `git archive` its files), and the text found there is then looked for in the project
//! as it is now. A line not committed yet, or a codecast outside git, is read in the project as
//! it is now.

use anyhow::{Context, Result};
use iwr_core::anchor;
use iwr_core::script;
use iwr_core::Project;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What [`fix`] did: how many refs it wrote with text, and the ones it left (where, and why).
pub struct Fixed {
    pub rewritten: usize,
    pub left: Vec<String>,
}

/// Rewrite the refs by number of every markdown file of the codecast `script` (a file, or a
/// `codecast/` directory with its topics and glossary); `path` is the project `now` was read from.
pub fn fix(script: &Path, path: &Path, now: &Project) -> Result<Fixed> {
    let repo = Repo::find(path);
    let mut thens: HashMap<String, Option<Project>> = HashMap::new();
    let mut out = Fixed { rewritten: 0, left: vec![] };
    for file in md_files(script) {
        let text = std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
        let todo: Vec<usize> = directive_lines(&text).into_iter().filter(|(_, refs)| refs.iter().any(|r| anchor::is_numeric(r))).map(|(i, _)| i).collect();
        if todo.is_empty() {
            continue;
        }
        let blame = repo.as_ref().map(|r| r.blame(&file)).unwrap_or_default();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        // the commit each ref by number was written in: the last one that added that ref to the
        // file, up to the one that last touched its line (a later edit of the line, say of its
        // other refs, may have kept a ref that had already drifted)
        // other refs, may have kept a ref that had already drifted); that last one next, for a
        // ref whose code was edited in between
        let mut when: HashMap<(usize, String), Vec<String>> = HashMap::new();
        for &i in &todo {
            let (Some(repo), Some(last)) = (repo.as_ref(), blame.get(&(i + 1))) else { continue };
            for r in split_directive(&lines[i]).map(|(_, _, refs)| refs).unwrap_or_default().into_iter().filter(|r| anchor::is_numeric(r)) {
                let mut shas: Vec<String> = repo.added(&file, &r, last).into_iter().collect();
                if !shas.contains(last) {
                    shas.push(last.clone());
                }
                for sha in &shas {
                    if !thens.contains_key(sha) {
                        let p = repo.project_at(sha).map_err(|e| eprintln!("  note: commit {}: {e:#}; its refs are read in the code as it is now", &sha[..12])).ok();
                        thens.insert(sha.clone(), p);
                    }
                }
                when.insert((i, r), shas);
            }
        }
        for i in todo {
            let at = format!("{}:{}", file.display(), i + 1);
            let then = |r: &str| -> Vec<&Project> {
                let v: Vec<&Project> = when.get(&(i, r.to_string())).into_iter().flatten().filter_map(|sha| thens.get(sha).and_then(Option::as_ref)).collect();
                if v.is_empty() { vec![now] } else { v }
            };
            let (line, n, left) = rewrite_line(then, now, &lines[i]);
            out.rewritten += n;
            out.left.extend(left.into_iter().map(|l| format!("{at}: {l}")));
            lines[i] = line;
        }
        let mut new = lines.join("\n");
        if text.ends_with('\n') {
            new.push('\n');
        }
        if new != text {
            std::fs::write(&file, new).with_context(|| format!("writing {}", file.display()))?;
        }
    }
    Ok(out)
}

/// The markdown files of a codecast: the file itself (and the glossary beside it), or every
/// `.md` under the directory.
fn md_files(script: &Path) -> Vec<PathBuf> {
    if script.is_file() {
        let g = crate::codecast::glossary_path(script);
        return std::iter::once(script.to_path_buf()).chain(g.is_file().then_some(g)).collect();
    }
    let mut out = Vec::new();
    let mut dirs = vec![script.to_path_buf()];
    while let Some(d) = dirs.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && !e.file_name().to_string_lossy().starts_with('.') {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// The `@`, `!` and `=` lines of a script (answers' indented ones too, not those inside a
/// fenced block), by index, with their refs.
fn directive_lines(text: &str) -> Vec<(usize, Vec<String>)> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if !fenced {
            if let Some((_, _, refs)) = split_directive(l) {
                out.push((i, refs));
            }
        }
    }
    out
}

/// A directive line cut into what comes before its refs (indent, `! `, `@ view:`), whether it
/// is a `!` line (several refs), and its refs.
fn split_directive(l: &str) -> Option<(String, bool, Vec<String>)> {
    let indent = &l[..l.len() - l.trim_start().len()];
    let t = l.trim_start();
    if let Some(rest) = t.strip_prefix("! ") {
        return Some((format!("{indent}! "), true, anchor::split_refs(rest)));
    }
    if let Some(rest) = t.strip_prefix("= ") {
        return Some((format!("{indent}= "), false, vec![rest.trim().to_string()]));
    }
    let rest = t.strip_prefix('@')?;
    let (view, r) = rest.trim().split_once(':')?;
    script::view_of(view.trim())?;
    Some((format!("{indent}@ {}:", view.trim()), false, vec![r.trim().to_string()]))
}

/// One directive line with its refs by number written with text: read in `then`, checked in
/// `now`. Gives the line, how many refs changed, and why the others did not.
/// The projects a ref may have been written against are tried in turn (`thens`): the first
/// whose text is still in `now` wins.
fn rewrite_line<'a>(thens: impl Fn(&str) -> Vec<&'a Project>, now: &Project, line: &str) -> (String, usize, Vec<String>) {
    let Some((head, many, refs)) = split_directive(line) else { return (line.to_string(), 0, vec![]) };
    let mut n = 0;
    let mut left = Vec::new();
    let refs: Vec<String> = refs
        .into_iter()
        .map(|r| {
            if !anchor::is_numeric(&r) {
                return r;
            }
            let mut why = format!("`{r}`: no text found that points back at it");
            for then in thens(&r) {
                let Some(new) = script::resolve(then, &r).and_then(|_| anchor::by_text(then, &r)) else { continue };
                match script::resolve_ref(now, &new) {
                    // a `#n` counts copies: one added or removed since moves it to other code
                    Ok(_) if anchor::copies(then, &new) != anchor::copies(now, &new) => {
                        if why.ends_with("back at it") {
                            why = format!("`{r}` was {new} when written, but that text has another number of copies now: pick the one meant");
                        }
                    }
                    Ok(_) => {
                        n += 1;
                        return new;
                    }
                    // the first project's reason is the one to tell
                    Err(e) if why.ends_with("back at it") => why = format!("`{r}` was {new} when written; now {e}"),
                    Err(_) => {}
                }
            }
            left.push(why);
            r
        })
        .collect();
    let body = if many { anchor::join_refs(&refs) } else { refs.concat() };
    (format!("{head}{body}"), n, left)
}

/// The git repository the project is in, and where the project sits inside it.
struct Repo {
    root: PathBuf,
    prefix: PathBuf,
}

impl Repo {
    fn find(path: &Path) -> Option<Repo> {
        let out = Command::new("git").arg("-C").arg(path).args(["rev-parse", "--show-toplevel"]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let root = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        let prefix = path.canonicalize().ok()?.strip_prefix(root.canonicalize().ok()?).ok()?.to_path_buf();
        Some(Repo { root, prefix })
    }

    /// The commit that last wrote each line of `file` (1-based), for committed lines only.
    fn blame(&self, file: &Path) -> HashMap<usize, String> {
        let (Some(dir), Some(name)) = (file.parent(), file.file_name()) else { return HashMap::new() };
        let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
        let Ok(out) = Command::new("git").arg("-C").arg(dir).args(["blame", "--porcelain", "--"]).arg(name).output() else { return HashMap::new() };
        let mut map = HashMap::new();
        for l in String::from_utf8_lossy(&out.stdout).lines() {
            let mut w = l.split(' ');
            let (Some(sha), Some(_), Some(fin)) = (w.next(), w.next(), w.next()) else { continue };
            if sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()) && sha.chars().any(|c| c != '0') {
                if let Ok(n) = fin.parse() {
                    map.insert(n, sha.to_string());
                }
            }
        }
        map
    }

    /// The last commit up to `upto` that added `text` to `file` (`git log -S`).
    fn added(&self, file: &Path, text: &str, upto: &str) -> Option<String> {
        let (dir, name) = (file.parent()?, file.file_name()?);
        let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
        let out = Command::new("git").arg("-C").arg(dir).args(["log", "--format=%H", "-S", text, upto, "--"]).arg(name).output().ok()?;
        String::from_utf8_lossy(&out.stdout).lines().next().map(str::to_string)
    }

    /// The project as it was at commit `sha`.
    fn project_at(&self, sha: &str) -> Result<Project> {
        let tmp = std::env::temp_dir().join(format!("codecast-fix-{}-{}", std::process::id(), &sha[..12]));
        std::fs::create_dir_all(&tmp)?;
        let res = (|| {
            let mut cmd = Command::new("git");
            cmd.arg("-C").arg(&self.root).args(["archive", "--format=tar", sha]);
            if !self.prefix.as_os_str().is_empty() {
                cmd.arg("--").arg(&self.prefix);
            }
            let mut archive = cmd.stdout(Stdio::piped()).spawn().context("running git archive")?;
            let tar = Command::new("tar").arg("-x").arg("-C").arg(&tmp).stdin(archive.stdout.take().context("git archive output")?).status().context("running tar")?;
            anyhow::ensure!(archive.wait()?.success() && tar.success(), "could not unpack the commit");
            Ok(iwr_core::analyze_path(&tmp.join(&self.prefix))?)
        })();
        let _ = std::fs::remove_dir_all(&tmp);
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_numbered_refs_of_a_line() {
        let src = "fn main() {\n    let a = 1;\n    let b = a + 1;\n    if b > 1 {\n        println!(\"{}\", b);\n    }\n}\n";
        let then = iwr_core::analyze_sources("t", "", vec![("src/main.rs".into(), src.into())]);
        // two lines were added since
        let now = iwr_core::analyze_sources("t", "", vec![("src/main.rs".into(), src.replacen("{\n", "{\n    let z = 0;\n    let y = z;\n", 1))]);
        let (l, n, left) = rewrite_line(|_| vec![&then], &now, "  ! crate::main/b3 node crate::main");
        assert_eq!((l.as_str(), n), ("  ! crate::main `if b > 1` node crate::main", 1), "{left:?}");
        let (l, n, _) = rewrite_line(|_| vec![&then], &now, "= src/main.rs:3:9-9");
        assert_eq!((l.as_str(), n), ("= crate::main `b` in `let b = a + 1;`", 1));
        let (l, n, _) = rewrite_line(|_| vec![&then], &now, "@ code:crate::main/b2");
        assert_eq!((l.as_str(), n), ("@ code:crate::main `let b = a + 1;`", 1));
        // a copy of the text was added above it: `#n` would land on the wrong one
        let twice = "fn main() {\n    let a = 1;\n    let a = 1;\n    let b = a + 1;\n}\n";
        let then2 = iwr_core::analyze_sources("t", "", vec![("src/main.rs".into(), twice.into())]);
        let now2 = iwr_core::analyze_sources("t", "", vec![("src/main.rs".into(), twice.replacen("{\n", "{\n    let a = 1;\n", 1))]);
        let (l, n, left) = rewrite_line(|_| vec![&then2], &now2, "! crate::main/b2");
        assert_eq!((l.as_str(), n), ("! crate::main/b2", 0));
        assert!(left[0].contains("another number of copies"), "{left:?}");
        // the code changed: left as it is, with why
        let gone = iwr_core::analyze_sources("t", "", vec![("src/main.rs".into(), src.replace("a + 1", "a + 2"))]);
        let (l, n, left) = rewrite_line(|_| vec![&then], &gone, "! crate::main/b2");
        assert_eq!((l.as_str(), n), ("! crate::main/b2", 0));
        assert!(left[0].contains("is not in crate::main"), "{left:?}");
        // not a directive, or in a fence
        assert!(directive_lines("Some text.\n```md\n! crate::main/b2\n```\n! x\n").iter().map(|(i, _)| *i).eq([4]));
    }
}
