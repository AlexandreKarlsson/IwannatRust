# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and the project uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Fixed

- `codecast video` took a part's video for up to date after the voice, size, fps, scale, crf,
  lead or tail had changed, as long as it was newer than its recording and text. Each video now
  keeps what it was filmed with in its `comment` tag and is filmed again when that differs
  (videos filmed before this are filmed again once).
- In a codecast, a cue that made the view wider or narrower without changing the `+` panel (a
  diagram or an empty selection hiding the details panel, a `|` side panel coming or going) left
  the camera aimed for the old size: the graph or its highlight sat off centre, often on the left
  half. The canvas now watches its own size and, once it holds still, aims the camera again,
  unless the viewer has moved the view since the cue.
- Code was drawn in a proportional font on Linux, in the browser and in `codecast video`: the
  font list had no Linux monospace font, and the Japanese fallback (Noto Sans CJK) came before
  the generic `monospace`. ASCII diagrams in comments came out crooked and lines took a width the
  size calculation did not expect. Code now picks DejaVu Sans Mono, Noto Sans Mono or Liberation
  Mono before the Japanese fonts, which only fill in the glyphs it lacks.
- A `+ view` cue squeezed the code panel to 600 px, so the code shrank to its smallest size and
  long lines wrapped. The panel now keeps the width the file's widest line needs at 11 px, up to
  half the window, and the view takes the rest.
- `codecast video` started the voice half a second into the video, and players or speakers that
  wake up late cut the first word. The first picture is now held one second, silent, before the
  recording starts (`--lead S`).
- `codecast video` laid the page out 720 px high at every size, which looked zoomed in: the
  focused box filled the stage and the code panel wrapped most lines. The page is now laid out as
  a 1920×1080 browser shows it (4K at twice the pixels; 720p keeps 1280×720), and the subtitle
  text is a share of the picture's height.
- A note with two pictures showed only the first: each picture alone in its paragraph could be
  as tall as the pane, so the second one fell below it. The pictures of a note now share the
  pane's height, all of them reduced by the same amount, and pictures written in one paragraph
  stand side by side, shrinking by one factor when the row is too wide.
- Sequence diagrams drew their messages as a wobbling curve with the arrow head pointing down:
  a step between two points on the same row was bent like a step between layers. A step aligned
  on either axis is now a straight line, so a message runs along its row and its head points at
  the receiver.
- `codecast video` filmed the playback speed menu (`1×`) above the caption; render mode now hides
  it with the audio bar.
- A codecast played from the plan page (`?page=plan`, where a jump from the cast map or a topic
  lands) stayed on the plan: the first cue's `@` view had been applied before the page took over,
  and the next cues without an `@` line left it there. Starting to play, or a cue reached on the
  plan page, now brings back the view the part's last `@` line set.
- Play brings the codecast back on stage at once: pressed on the cast map, the settings, or a view
  opened while paused, it showed the cue's view only from the next cue on. It now closes the page
  and re-applies the current cue (with its part's last `@` view).
- A scene or a chart in the view (`@ scene`, `@ chart`) takes the whole page during a codecast: the
  file tree steps aside, a scene grows to 3× its drawn size (1.8× before).
- Dark themes drew the browser's own widgets light: the file picker button of the script loader
  showed light-grey text on a light-grey button. Every theme now sets its `color-scheme`, so file
  buttons, checkboxes, number spinners, scrollbars and dropdown lists follow it, and the file
  picker button looks like the other buttons.

### Added

- `codecast video`: subtitle tracks in the MP4, which the viewer turns on in their player
  (none shows by itself, nothing is drawn in the picture): the captions, a track per language,
  timed by the recording's cues and cut into subtitles of up to two lines. One in the voice's
  language by default; `--cc en,ja` / `[video] cc = ["en", "ja"]` choose them, `--cc none` turns
  them off. Translations come from `translations/<lang>.json` and the cache, as the player's
  subtitles. Changing them does not film again (the tracks are swapped in seconds); the joined
  video carries them too.
- `codecast video --join` (`[video] join = true`): also one MP4 of the whole codecast or topic,
  named after its folder, the parts end to end with a chapter each that players list and jump
  to, and a `.chapters.txt` of `0:00 Name` lines for a video description. The parts' videos
  stay, so changing one part films only that part again; joining copies the picture and takes
  seconds.
- `codecast video`: each part opens on a title card, its name in big letters (with its number,
  the codecast's title and its plan line) in the codecast's theme and title font, that fades out
  over the stage before the voice starts. 2.5 seconds by default; `--card S` / `[video] card`
  change it, 0 turns it off.
- A showcase topic, *IwannatRust in 90 seconds* (`codecast/00-in_90_seconds/`): every feature
  once on the tool's own code, filmed for the README.
- Spoken text: initials people say as a word are said that way out of the box — `JSON` "jay son",
  `MAC` "mac", `YAML`, `RAM`, `GUI` "gooey", `ASCII`, `UART`, `OAuth`, `stdin`, `sudo`… — and more
  initials are spelled (`UUID`, `LED`, `GPIO`, `MQTT`, `JWT`…). A `spell:` or `pronounce:` line
  still wins.
- Scenes: lights. `{*id 250:#.}` blinks an object (one character per step, `#` lit, `.` dark,
  `x3` to stop after three rounds on the last step, `{*id}` alone to stop); lights started by one marker keep in
  step, so a pattern travelling over a panel is one timeline per light. `codecast check` reports a
  pattern it cannot read.
- Scenes: an icon that lands on another object no longer covers it. It is drawn small in a strip
  under the object (`:::under`, the default), or in its place with `:::replace` (the object comes
  back when the icon moves on). An icon may now be written on an object's cells.

- Scenes: a ```` ```scene ```` block places objects on a grid (shapes, sizes, states such as `off`,
  lines between objects or cells), shown with `@ scene` or `| scene`. Markers in a cue's text move
  it on that word: `{>id 3,1}`, `{=id off}`, `{=id "text"}`, with the chart markers `+ - !` and
  callouts. `codecast check` reports what would draw badly. The tour has a topic about them
  (`codecast/01-scenes/`).
- A markdown file of the project (`README.md`, `docs/*.md`) opens in the Code view as a page, like
  zensical draws it: content tabs (`=== "Name"`, `===+`, `'Name'`), admonitions, tables, coloured
  code blocks, and its `mermaid` flowcharts and sequences drawn as diagrams (other kinds of mermaid
  stay code). Its front matter is left out; the split button shows its source beside it, and a cue
  that points at its lines opens the source.
- Pictures: `![alt](img/flow.png)` in a note, an answer or the glossary shows a file kept next to
  the codecast; a scene object written `![caption](img/server.png)` draws it into its cells (an
  `image` shape, or inside a box) and `{=id "![Down](img/down.png)"}` swaps it. `codecast serve`
  serves the pictures, `codecast export` copies them, `codecast check` reports missing ones.
  A picture alone in its paragraph follows the window: as wide as the panel, never taller than
  the pane.
- Notes (`| md`) read like a documentation page: admonitions (`!!! tip "Title"` over an indented
  body, `???` folded, `???+` open, GitHub's `> [!NOTE]`) in twelve kinds with their colour and icon,
  code blocks with a `title="src/main.rs"` and a copy button, framed tables, round task boxes,
  larger headings and framed `code` spans.
- A codecast points into a note: `!` glows and scrolls to a heading (`! the-steps`), a list item
  (`! the-steps/2`), a table row or column, a titled admonition. Notes have tabs (`=== "Name"`
  over an indented body; `!` on a tab or on anything inside opens it) and draw a `~~~mermaid`
  block as a small diagram whose nodes and sequence messages glow by id. Small diagrams show the
  text of their edges.
- Blocks are written once: a part that names by title a block it does not have (`| md:Steps`,
  `@ diagram:Bus`, `| bytes:Frame`, charts, scenes, examples) is lent the one written in another
  part or before the first part. The tour has a topic about both (`codecast/02-notes/`, with its
  Japanese translation). A translated note keeps the names the script uses: its title for
  `| md:<title>`, its ids for `!`; tab lines and `~~~` code blocks are no longer sent to translation
  as prose.
- Playback speed for recordings: a menu beside the audio bar (0.75× to 2×, remembered). The cues,
  chart markers and the length shown follow it; videos are still rendered at the recorded speed.

### Changed

- Recordings and videos are named with underscores only: `01-welcome_en_am-michael.ogg` + `.times`,
  `01-welcome_ja_jf-alpha.ogg`, videos `01-welcome_ja.mp4` (`_ja_sub-en.mp4` with subtitles); the
  voice's own `_` is written `-`. Loading a codecast directory renames files under the older dotted
  names (`01-welcome.ja.jf_alpha.ogg`, `01-welcome.am_michael.mp4`) once.
- `!` on the plan page takes part numbers and ranges (`! 2-9`): those parts glow, the others dim.
- A codecast's own diagram fills the stage when no side panel is open (no item details beside
  it), and the camera keeps the whole diagram while it reads, else frames the lit nodes without
  leaving an empty band.

### Added

- The interface speaks English and Japanese: every button, menu, setting, tooltip and message,
  picked from the top bar or Settings › Appearance › Interface language, saved in the browser,
  first taken from the browser's languages (`?ui=ja` in the URL for one visit). Separate from the
  codecast language. Texts live in `crates/iwr-ui/i18n/<lang>/*.toml` and
  `crates/iwr-core/i18n/<lang>/*.toml`; the build turns them into typed functions and fails on a
  missing key, a differing `{argument}` or a missing plural form (`crates/iwr-i18n-gen`,
  `docs/i18n.md`). A test fails on English text left in the UI code. Japanese system fonts back
  every font stack.
- The built-in tour, generated tours (`architecture_tour`…), view names, empty-view notes and item
  details are told natively in Japanese when the codecast plays in Japanese; only the author's
  own text inside them (doc comments, `//` notes, TODOs) goes through the translation.
  `codecast guide --lang ja` prints the Japanese walkthrough.
- A Japanese tutorial, written in Japanese and recorded with Kokoro `jf_alpha`
  (`crates/iwr-ui/assets/tutorial/ja/`), played when the interface is in Japanese.
- `codecast voice --written`: record parts already written in `--lang` as they are.

- `codecast video`: films each recorded part of a codecast as an MP4 (`NN-part.<voice>.mp4`, H.264 +
  AAC) of the stage alone, no controls, in the theme and fonts of `codecast.toml`. 4K by default
  (`--size 4k|1440p|1080p|720p|WxH`; the page keeps a 720 px-high layout at every size, only
  sharper). Frames are drawn on virtual time in headless Chromium, so the picture follows the
  recording exactly however slow the machine. `scripts/iwr video [P]` runs it in Docker
  (`docker/video/Dockerfile`: Chromium, ffmpeg, fonts). No text under the picture unless subtitles
  are asked for: `--sub en` adds a subtitle band (`--lang ja --sub en`: Japanese voice, English
  subtitles). `[video]` in `codecast.toml` sets the defaults (size, fps, scale, crf, sub).
  The player's render mode (`/?render=N&voice=V&lang=L&sub=S`) is what it films.
- Charts for a signal over time: `min:` / `max:` set the value axis, `dash:` draws series dashed
  (thresholds), `series: raw line:::hidden` with `+@line` / `-@line` markers shows a series later,
  `[a..b] "label"` shades a span of rows (`[]` clears), `+a..b` shows a range of rows, a threshold
  line with the label of one already drawn moves it and `--` clears them. Lines of more than 16 rows
  drop their dots and thin their x labels.
- Subtitles: the caption again in a second language under the one that plays (talk in Japanese,
  follow in English). Picked in Settings › Codecast › Subtitles or from the player's 💬 menu; only
  languages whose text already exists are offered (the English source, `translations/<lang>.json`,
  the translation cache, an export's map), the others are greyed out with the command that makes
  them. `POST /api/subtitles/LANG` returns the existing translations without running the model.

### Changed

- Source panes (Code view, details panel) size the code to their width: the longest line of the
  file fills the pane (10 to 20 px). Below 10 px the size stops and long lines wrap instead.
- A codecast's panel focus is gentler: the focused panel grows less, the others keep more room.
- The `examples/demo` project and its codecast are gone: IwannatRust's own tour (`codecast/`,
  `scripts/iwr self`) is the example. `scripts/iwr` commands default to this repository; the tests
  keep the small crate as `crates/iwr-core/tests/fixtures/demo`.
- The CLI is now called `codecast` (`codecast serve .`, `codecast check codecast/`, `codecast voice`).
  `iwr` still works for now: it says so and runs `codecast`.
- Voice and translation run the same on Linux, macOS and Windows and need nothing installed first:
  their Python environment is made by [uv](https://docs.astral.sh/uv/) (the one on `PATH`, or one
  downloaded into the cache, which fetches Python too). The cache moved to the platform's cache
  directory (`~/.cache/codecast`, `~/Library/Caches/codecast`, `%LOCALAPPDATA%\codecast`); an
  existing `~/.cache/iwr` is moved there. `CODECAST_KOKORO` / `CODECAST_TRANSLATE` replace the
  `IWR_…` variables, which are still read.
- `+ zoom` fits the screen instead of blowing it up. In the Code view each pane zooms in place onto
  its own highlight (the text reflows, the source stays whole on screen, lit lines fit the pane's
  width, the sidebar narrows); a graph's highlight is framed by the camera (legend and details
  panel untouched); a panel or spot still scales the middle of the screen. Every zoom stops where
  the target's biggest text reaches ~17 px on a 1080p screen (15 to 22 px with the window's
  height), where it used to go up to 2.2× whatever the text size. `+ view` keeps the details panel
  at about a quarter of the screen (260 to 460 px) instead of 260 px, so its source stays readable.

### Added

- Agent Skill `iwr-commenting` (`skills/`): teaches AI agents to comment Rust code so it reads
  well in IwannatRust, with how to check the result. Installable in Claude Code as a plugin
  (`/plugin marketplace add AlexandreKarlsson/IwannatRust`); other agents copy the folder.
- First start: the app asks whether you have used it before; *No* plays the tutorial, which is
  itself a codecast, recorded with a natural voice and shipped with the app, played on the open
  project (player, file tree, Code view, views, sketch, side note, question, the top bar's buttons,
  writing your own). The top bar's *?* button asks again. After it, the codecast button plays the
  project's own codecast again (it used to fall back to the built-in tour).
- Presenter zoom: `+ zoom` scales the middle of the screen onto what the cue highlights (graph
  nodes, blocks, lines, files), `+ zoom files` / `+ zoom side` onto a panel or a part of the app.
  The tutorial uses it, opens on why IwannatRust exists (a sketch and a note with icons: every
  project gets a virtual presentation that stays on track), and says where each control is before
  naming it.
- Codecast spots: `+ search`, `+ player`, `+ settings`… light up a part of the app (ring, the rest
  dimmed, the player readable), from that cue on.
- Codecast panels: a `+ files` / `+ items` / `+ view` / `+ source` line enlarges that panel from
  that cue on (the others shrink, the camera follows); `+` alone gives the normal sizes back.
  Without one nothing changes.
- Folder refs: `! src/storage/` highlights a folder of the file tree. A cue that highlights files
  or folders closes every other folder and opens the way to them.

- Own translations: `iwr translate --pieces` prints a codecast's pieces as JSON to translate with
  another tool (DeepL, an LLM…); saved as `translations/<lang>.json` next to the codecast, they win
  over the offline model (player, `iwr voice --lang`, `iwr export --lang`). The docs, Settings and
  the Generate page now say the offline translation is rough for now and show how.
- Popups: a `^ <text>` line above a cue (or inside a `?` answer) shows a small card with a path,
  endpoint, command or name while that cue plays. Never spoken, never translated, not part of a
  recording's hash. `iwr check` notes hyphenated words, paths and HTTP requests in spoken text,
  and the writing guide asks for words in the voice and exact text in a popup.
- Several recorded voices per codecast: `iwr voice` writes `NN-part.<voice>.ogg` + `.times`, so
  recording another voice keeps the first (older `NN-part.ogg` files are renamed to their voice on
  the next run). The player shows a *recorded voice* chip with a picker (avatar, accent, parts
  covered), remembered per browser. Script lines `audio.en.am_adam:` / `times.en.am_adam:`.
- Out-of-date recordings: when a part's text changes, the Generate page lists the stale
  recordings by voice and offers *Regenerate* (same voice, speed, pause, compression) or *Delete*,
  per voice or all, and removes recordings of parts that are gone; the top-bar badge turns orange.
  API: `POST /api/voice/refresh`, `POST /api/voice/clean`.
- Control flow: ⊕ on a call unfolds the callee's flow in place, framed, spliced between the call
  and what follows (up to 3 levels deep, never recursive). Clicking a step inside selects the
  callee's source.

- Generate page (top bar → *generate*, with `iwr serve`): record the codecast's voice with Kokoro
  from the browser. Pick the language, a voice from a gallery (▶ plays a sample), speed, pause
  between cues and compression, and the parts (missing or changed ones by default); a live
  progress bar follows every cue with the time left, and *Cancel* keeps finished parts. The top
  bar shows how many parts need a recording, or a progress ring while one runs; the player loads
  the new recordings when it ends. API: `/api/voice`, `/api/voice/job`, `/api/voice/cancel`,
  `/api/voice/preview`. `?page=generate` / `?page=settings` open a page from the URL.

- Codecast examples: a ```` ```json Body ```` block (also csv, tsv, yaml, toml, xml, http, sql, sh,
  text) shows sample data in the side panel with `| example:Body`; `!` glows its keys or csv columns.
- Writing guide: a *Voice* section (plain words, one metaphor per idea, show the data) and an
  *Examples* section, both in `iwr brief --guide`.
- Coloured Rust code: the source panes (Code view and details) are syntax highlighted, and each
  line carries the colour of its item (function, method, struct, impl…) as a gutter stripe and a
  light tint, plus the colour of its block (if, match, loop, `?`…), matching the boxes. Signatures
  and types in the blocks, details and tooltips are coloured too.
- `codecast.toml` next to the script: the author's look and defaults for the viewer — theme,
  colour overrides (`[colors]`), fonts (`[fonts] title` for the titles in the graph boxes and the
  codecast headings, `text`, `code`; a font file shipped with the codecast or an installed font's
  name), voice mode, browser voice (`tts_voice`), language, rate, full tour, glossary. Values are
  applied when new or changed by the author, then the viewer's own choices stay; `lock = true`
  fixes theme, fonts, language and voice. Served at `/api/config` (fonts through `/api/codecast/`),
  exported as `codecast.json` + `codecast/<font>`, validated by `iwr check`.
- 31 bundled fonts (woff2, from the Club-App font folder) shown as a gallery in Settings →
  Appearance: the viewer picks one for the box titles and one for the interface text;
  `[fonts] title = "lost-tumbler"` picks one for a codecast. `lock` now covers fonts too.
- 24 more themes (32 in all): Dracula, Monokai, Gruvbox (dark and light), Catppuccin, Latte,
  Tokyo Night, One Dark, GitHub (light and dark), Rosé Pine, Rosé Dawn, Everforest, Kanagawa, Ayu
  Light, Synthwave, Ocean, Sakura, Mint, Desert, Coffee, Matrix, Cyberpunk, High Contrast. The
  catalogue lives in `iwr_core::config::THEMES`.
- `docs/commenting.md`: how to comment code so it reads well in the UI — which comment becomes
  which box title, flow node or exit arrow, the title rules (one line, ≤ 60 characters, blank line
  after a `//!` / `///` title), doc pages, a checklist.
- Settings page redesigned: side menu that follows the scroll, card sections, theme cards drawn as
  a small interface in their colours (All / Dark / Light), font cards drawn in their font,
  switches, steppers.
- Settings → *Codecast design*, behind a *Create the codecast configuration* button with an ⓘ explanation: build `codecast.toml` in the UI with a live preview —
  theme, language, voice, browser voice, rate, tour, glossary, lock, fonts (upload a font file into
  `codecast/fonts/`), a colour picker per theme variable (folded under *Custom colours*) — then save it next to the script
  (`POST /api/config`, `POST /api/font/NAME`, loopback same-origin only) or download it.
- Codecasts in other languages, translated when played: a language menu in the player (and
  Settings, or `?lang=ja`) translates the script, generated tours, questions and glossary answers
  with an offline Argos model behind `iwr serve` (`POST /api/translate/LANG`, cached in
  `~/.cache/iwr/translate`), and the browser speaks it with a voice of that language. Code stays as
  written (protected by backticks during translation). No translated files next to the codecast;
  `iwr translate codecast/ --lang ja` prints the translation, `iwr export --lang ja` bakes it into a
  static site.
- `iwr voice codecast/ --lang ja` (also fr, es, it, pt): records each part translated, with a
  Kokoro voice of that language (Japanese phonemes by misaki), into `NN-part.ja.ogg` +
  `NN-part.ja.times` next to the English ones. The player plays them when the codecast is played
  in that language; they go stale with the English text.
- Tours read `//!` docs written as pages (`#` headings, tables, lists) in full: the side panel shows
  the doc, then each section while it is read (table rows spoken as "cell: header value"). Applies
  to `architecture_tour` (crate doc in the intro, then each module), `files_tour` and the built-in
  tour. Speech reads paths and `<placeholders>` (`gw/data/<node>` → "gw slash data slash node").
- `iwr voice codecast/`: records each part file with Kokoro TTS (Python sidecar `kokoro-onnx`, set up
  on first use) into `NN-part.ogg` (Opus, ~18 kbps, meant to be committed) + `NN-part.times`; the
  loader feeds the times to the cues as a `times:` line, so recording mode follows the script
  without `[t]` edits. Per-cue clip cache. A part whose text changed since its recording is left
  out by the loader and spoken by browser TTS in recording mode (`serve` / `iwr check` name it).
- Codecasts: `spell: IP, CoAP, HTTP` (script header or glossary) reads words letter by letter.
- Codecasts: a **side panel** next to the view, opened by `|` lines (sticky inside a part, `|` alone
  closes it): `| bytes:Frame` shows a ```` ```bytes Frame ```` block, `| md:Steps` a ```` ```md ````
  block, `| diagram:2` a mermaid block drawn small. `!` refs glow its fields and nodes beside code refs.
- ```` ```bytes ```` blocks: byte layouts (`id size [format] description`, number types with
  endianness, sizes from earlier fields, `*` for the rest) with an optional `sample:` decoded into
  each field's value; drawn as a coloured byte strip plus a field table (`iwr_core::bytes`).
- Markdown in answers and notes: numbered and nested lists, tables, `###` headings.
- Common initials (`ID`, `IP`, `URL`, `API`, `JSON`, `HTTP`, `SQL`, `CPU`… `speech::BUILTIN_SPELL`) are
  spelled out by default, plurals included; a script's `spell:` or `pronounce:` line still wins.

### Changed

- Codecast refs: `file:line[:c1-c2]` works on any file of the repository (Terraform, YAML…),
  not only `.rs` files.
- Module paths: a crate is named after its `[package] name` when its folder differs; a ref by
  its folder name (`! config-server`) still finds the crate, not only the folder.
- Recorded voice: a part the picked voice has no up-to-date recording of is spoken by the browser
  voice instead of another recorded voice; the voice chip warns (`⚠ 7/9`) and the voice list names
  the missing parts.
- Control flow: a group of `let`s reads *define a, b, c +2*, a group of assignments *update x, y*;
  the code moves to the hover details, so a group can hold up to 8 statements. The guide's step
  title follows.

- Architecture view hides test modules (`#[cfg(test)] mod tests`, files under `tests/`) unless
  Settings → *tests* is on; the built-in tour skips them too.

### Fixed

- A chart marker glued to the next word (`the line, {--10}ten thousand`) no longer eats the space
  before it: the caption and the voice read "the line, ten thousand", not "the line,ten thousand".
- Edge labels no longer cover box names: the layered layout widens the gap between two layers
  when a label needs room (left-to-right diagrams), a label with no free spot on its arrow (a
  self-loop) moves to the nearest free one, wide characters (CJK, emoji) count double in label
  widths. Mermaid self-loops (`a --> a`) are drawn as a loop instead of nothing.
- Graph arrows readable on big graphs: boxes are opaque (arrows no longer show through their text),
  long arrows cross each layer straight instead of cutting corners through boxes, ends spread
  along a box side instead of piling into its centre, fewer crossings (best ordering kept, then
  neighbour swaps), and edge labels are drawn above the boxes at a spot on their arrow that
  covers no box, group title or other label.
- Diagram arrows between groups go around boxes and other groups (straight runs, rounded
  corners) instead of cutting straight through them.
- `pronounce:` lines in a script or glossary now win over the built-in pronunciations, as documented.

## [0.1.0] - 2026-10-07

First release.

### Added

- **Analysis** (`iwr-core`): parses a crate or workspace into a model of modules, items, calls,
  control flow, types and errors. UI-free, also compiles to wasm.
- **Eight views**: code blocks next to the source, call tree, control flow, architecture,
  branch tree, structure, types & traits, error flow. Hover for details, click to open,
  expand to inline, pan/zoom/fit.
- **Codecasts**: a narrated tour on top of the graphs. Each cue switches view, glows nodes,
  highlights source lines and tokens. Built-in tour when no script is given.
  - Markdown scripts: one `codecast.md` or a `codecast/` directory with one file per part.
  - Voices: browser text-to-speech, recorded audio per part, or silent reading.
  - Questions from the script and a built-in Rust glossary; clicking one pauses and answers.
  - Mermaid diagrams drawn by the player, with glow, grouping and reveal steps.
  - Plan page (`@ plan`) listing every part; both tours open on it.
- **CLI** (`iwr`): `serve` (live reload), `export` (static site), `brief` (text brief for writing
  a codecast), `check` (validate refs), `speak`, `analyze` (raw JSON).
- **UI**: settings page, eight themes, resizable panels, logo and favicon.
- **Docs and examples**: writing guide, demo project with an eleven-part codecast, and a
  ten-part codecast of this repository (`scripts/iwr self`).

### Fixed

- Arrow heads on side-attached edges in left-to-right diagrams now point along the line.
- A live reload during a codecast keeps the camera; the server ignores file-access events.
- Text-to-speech stops with a clear message when the browser has no working voice.

[0.1.0]: https://github.com/AlexandreKarlsson/IwannatRust/releases/tag/v0.1.0
