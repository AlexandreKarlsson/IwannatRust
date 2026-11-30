## The codecast format
@ code:iwr-core::script::parse
! iwr-core::script::parse
A codecast is a markdown file: headings for parts, one line per spoken cue, and short directive lines above a cue that say what to show. parse reads it, and it never fails: an unknown line is simply spoken.
! iwr-core::script::parse `let mut part = Part { name: "Codecast".into(), ..Default::default() };` `let mut pending = Cue::default();`
Two accumulators: the part being filled, and pending, the cue being built from the directive lines above its text.
! iwr-core::script::parse `for raw in text.lines()`
One loop over the lines, and a chain of prefixes. Each branch either changes state and continues, or finishes a cue.
! iwr-core::script::parse `if let Some((_, _, buf)) = fence.as_mut()` `close_fence(fence.take(), &mut part);`#1
A mermaid fence is captured whole: when it closes, the block is parsed as a diagram and attached to the part.
sp: And the questions I can click, where do their answers live?
! iwr-core::script::parse `if let Some((q, _)) = question.as_mut()` `q.answer.push_str(t)`
Indented lines after a question mark are the answer. An answer may carry its own directives, so it can point at the code it talks about.
! iwr-core::script::parse `if let Some(rest) = t.strip_prefix("## ")` `s.parts.push(std::mem::take(&mut part))` `part = Part { name: rest.trim().to_string(), ..Default::default() };`
A second-level heading closes the current part and starts a new one. Parts are what the player lets you pick from a menu.
! iwr-core::script::parse `if let Some(rest) = t.strip_prefix('@')` `if let Some(rest) = t.strip_prefix('!')` `if let Some(rest) = t.strip_prefix('=')` `if let Some(rest) = t.strip_prefix('>')`
= iwr-core::script::parse `t.strip_prefix('@')` in `if let Some(rest) = t.strip_prefix('@') {`
The four directives: at sign for the view, bang for the highlights, equals for the code to underline, greater-than for a diagram move. Each one fills a field of pending and continues.
! iwr-core::script::parse `pending.set_say(t);` .. `part.cues.push(std::mem::take(&mut pending));`
= iwr-core::script::parse `std::mem::take(&mut pending)` in `pending.set_say(t); part.cues.push(std::mem::take(&mut pending));`
Any other line is spoken text. It completes the cue: pending is taken out with `mem::take`, which leaves a fresh default behind for the next one.
? What does mem take do?
  `std::mem::take` swaps a value with its default and gives you the old one. Here it hands the finished cue to the list and leaves an empty cue in pending, in one move, without cloning and without a second variable. It is the idiom for "pop the current thing and start over".
sp: What happens when a writer makes a typo in a ref?
@ flow:iwr-core::script::check
Writers make mistakes, so check walks the parsed script and verifies every ref against the Project: items, quoted code, files, and diagram node ids. codecast check prints whatever does not resolve.
! iwr-core::script::check `if let Some(show) = &c.show` `t.show(p, part, &at, show, &mut bad)` `if let Some(refs) = &c.hl` `t.hl(p, &at, refs, &mut bad)`
The at sign is sticky, so a small Track remembers which view is current. While a diagram is shown, the bang refs are node ids, not code. Which brings us to diagrams.
