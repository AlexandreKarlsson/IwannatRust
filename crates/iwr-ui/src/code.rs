//! "Code" view: the source as simple nested blocks, side by side with the real
//! source. Hovering a block highlights its lines and vice versa.

use crate::i18n::t;
use crate::source::{self, RustText};
use crate::theme::node_color;
use crate::State;
use dioxus::prelude::*;
use iwr_core::model::{Block, BlockKind, Item, ItemExtra, ItemKind, Span};
use iwr_core::script::Resolved;
use iwr_core::views::{Mode, NodeKind};
use std::rc::Rc;

pub fn block_color(k: BlockKind) -> &'static str {
    match k {
        BlockKind::Fn => node_color(NodeKind::Function),
        BlockKind::Let => "#94a3b8",
        BlockKind::Stmt => "#64748b",
        BlockKind::Call => node_color(NodeKind::Call),
        BlockKind::Macro => "#64748b",
        BlockKind::If | BlockKind::ElseIf => node_color(NodeKind::If),
        BlockKind::Else => "#ca8a04",
        BlockKind::Match => node_color(NodeKind::Match),
        BlockKind::Arm => "#fb923c",
        BlockKind::Loop => node_color(NodeKind::Loop),
        BlockKind::Return => node_color(NodeKind::Return),
        BlockKind::Break => node_color(NodeKind::Jump),
        BlockKind::Continue => node_color(NodeKind::Jump),
        BlockKind::Propagate => node_color(NodeKind::Propagate),
        BlockKind::Panic => node_color(NodeKind::Panic),
        BlockKind::Await => node_color(NodeKind::Await),
        BlockKind::Unsafe => "#f87171",
        BlockKind::Closure => "#a78bfa",
    }
}

fn block_word(k: BlockKind) -> &'static str {
    match k {
        BlockKind::Fn => "fn",
        BlockKind::Let => "let",
        BlockKind::Stmt => "",
        BlockKind::Call => "call",
        BlockKind::Macro => "macro",
        BlockKind::If => "if",
        BlockKind::ElseIf => "else if",
        BlockKind::Else => "else",
        BlockKind::Match => "match",
        BlockKind::Arm => "arm",
        BlockKind::Loop => "loop",
        BlockKind::Return => "return",
        BlockKind::Break => "break",
        BlockKind::Continue => "continue",
        BlockKind::Propagate => "?",
        BlockKind::Panic => "panic",
        BlockKind::Await => "await",
        BlockKind::Unsafe => "unsafe",
        BlockKind::Closure => "closure",
    }
}

/// Strip the leading keyword from a label so the coloured tag carries it instead.
fn strip_label(k: BlockKind, label: &str) -> String {
    let prefixes: &[&str] = match k {
        BlockKind::If => &["if "],
        BlockKind::ElseIf => &["else if "],
        BlockKind::Match => &["match "],
        BlockKind::Loop => &["for ", "while ", "loop"],
        BlockKind::Return => &["return ", "return"],
        BlockKind::Let | BlockKind::Call | BlockKind::Propagate | BlockKind::Panic | BlockKind::Await => &["let "],
        _ => &[],
    };
    for p in prefixes {
        if let Some(r) = label.strip_prefix(p) {
            return r.to_string();
        }
    }
    label.to_string()
}

fn contains(outer: &Span, inner: &Span) -> bool {
    outer.file == inner.file && outer.line_start <= inner.line_start && outer.line_end >= inner.line_end
}

#[component]
pub fn CodeView() -> Element {
    let mut state = use_context::<State>();
    let project = state.project.read().clone();
    let Some(p) = project else { return rsx! { div { class: "code-view", div { class: "status", {t::code::loading()} } } } };
    // which file?
    let file = (*state.code_file.read())
        .or_else(|| (*state.selected.read()).map(|id| p.item(id).span.file))
        .or_else(|| (*state.root.read()).map(|r| p.item(r).span.file))
        .unwrap_or(0)
        .min(p.files.len().saturating_sub(1));
    let show_source = *state.show_source.read();
    let split = *state.split.read();
    let hover = *state.hover_span.read();
    let sel_span = *state.selected_span.read();
    let hl_refs = state.hl.read().clone();
    let code_mark = *state.code_mark.read();
    let sf = p.file(file);
    let shaded = source::shaded(&p, file);
    // top-level items of this file (methods are rendered under their impl)
    let mut items: Vec<&Item> = p.items.iter().filter(|i| i.span.file == file && i.kind != ItemKind::Method).collect();
    items.sort_by_key(|i| i.span.line_start);
    let files: Vec<(usize, String)> = p.files.iter().map(|f| (f.id, f.path.clone())).collect();
    let module_doc = p.modules.iter().find(|m| m.file == Some(file)).and_then(|m| m.doc.clone());
    // a markdown file is drawn as a page (tabs, admonitions, diagrams), its source beside it
    let page = (!sf.is_code() && sf.text && is_markdown(&sf.path)).then(|| front_matter_off(&sf.content).to_string());
    // another non-Rust text file has no blocks: its coloured source takes the whole view
    let source_only = !sf.is_code() && sf.text && page.is_none();
    // a cue that enlarges the source, or that points at lines of a page, shows it
    let cue_lines = page.is_some() && (hl_refs.iter().any(|r| r.span.file == file) || code_mark.is_some_and(|m| m.file == file));
    let show_source = show_source || source_only || cue_lines || *state.focus.read() == Some(iwr_core::script::Panel::Source);

    // scroll the source to the selection when it changes
    use_effect(move || {
        if let Some(s) = *state.selected_span.read() {
            state.scroll_to(&format!("S{}", s.line_start));
        }
    });

    // hovering a source line → deepest block containing it
    let p2 = p.clone();
    let line_hover = move |ln: usize| {
        let mut best: Option<Span> = None;
        for it in p2.items.iter().filter(|i| i.span.file == file && i.span.contains_line(ln)) {
            if let Some(b) = it.fn_info().and_then(|f| f.blocks.as_ref()) {
                if let Some(d) = b.deepest_at(ln) {
                    best = Some(d.span);
                    break;
                }
            }
            if best.map(|b| !contains(&b, &it.span) || b.line_end - b.line_start > it.span.line_end - it.span.line_start).unwrap_or(true) {
                best = Some(it.span);
            }
        }
        state.hover_span.set(Some(best.unwrap_or(Span { file, line_start: ln, col_start: 1, line_end: ln, col_end: 1 })));
    };

    rsx! {
        // the file's widest line (`--cols`): a `+ view` cue leaves the source pane room for it
        div { class: "code-view", style: source::lines_style(&shaded),
            onmounted: move |e| {
                let el = e.data();
                spawn(async move {
                    if let Ok(r) = el.get_client_rect().await {
                        state.canvas_rect.set((r.origin.x, r.origin.y, r.size.width, r.size.height));
                    }
                });
            },
            if !source_only {
                div { class: if show_source { "blocks-pane half" } else { "blocks-pane" }, style: if show_source { format!("flex: 0 0 {:.1}%", split * 100.0) } else { String::new() }, onmouseleave: move |_| state.hover_span.set(None),
                    // what a codecast's `+ zoom` scales in place (`tutorial::Zoom`)
                    div { class: "zoom-box",
                        div { class: "file-bar",
                            FilePick { file, files: files.clone() }
                            if page.is_none() { span { class: "status", {t::code::items(items.len())} } }
                        }
                        if let Some(text) = page {
                            div { class: "side-note mdfile", crate::md::Markdown { text, page: true } }
                        }
                        if let Some(d) = module_doc {
                            div { class: "moddoc", "{d}" }
                        }
                        if !sf.text {
                            div { class: "status", style: "margin-top:20px", {t::code::binary()} }
                        }
                        for it in items {
                            ItemBlock { id: it.id, hover, sel_span, hl: hl_refs.clone() }
                        }
                    }
                }
            }
            if show_source {
                if !source_only {
                    div { class: "resizer", onmousedown: move |e| { e.prevent_default(); state.drag.set(Some((2, e.data().client_coordinates().x, *state.split.read()))); } }
                }
                div { class: "source-pane", onmouseleave: move |_| state.hover_span.set(None),
                    div { class: "zoom-box",
                        if source_only {
                            div { class: "path", FilePick { file, files } }
                        } else {
                            div { class: "path", "{sf.path}" }
                        }
                        div { class: "lines", style: source::lines_style(&shaded),
                        for (i, line) in sf.content.lines().enumerate() {
                            {
                                let ln = i + 1;
                                let is_hover = hover.map(|h| h.file == file && h.contains_line(ln)).unwrap_or(false);
                                let is_sel = sel_span.map(|s| s.file == file && s.contains_line(ln)).unwrap_or(false);
                                let is_nar = hl_refs.iter().any(|r| r.span.file == file && r.inner && r.span.contains_line(ln));
                                let mark = source::mark_range(code_mark, file, ln, line.chars().count());
                                let mut lh = line_hover.clone();
                                rsx! {
                                    div { class: format!("line{}{}{}", if is_hover { " hl" } else { "" }, if is_sel { " fn" } else { "" }, if is_nar { " nar" } else { "" }), id: "S{ln}",
                                        onmouseenter: move |_| lh(ln),
                                        {source::line_body(&shaded, ln, mark)}
                                    }
                                }
                            }
                        }
                        }
                    }
                }
            }
        }
    }
}

/// A markdown file, drawn as a page.
fn is_markdown(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.ends_with(".md") || p.ends_with(".markdown")
}

/// The text after a page's front matter (`---` YAML `---` at the top, as zensical and MkDocs
/// read it): the page does not show it.
fn front_matter_off(text: &str) -> &str {
    let Some(rest) = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n")) else { return text };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        if line.trim_end() == "---" {
            return &rest[at..];
        }
    }
    text
}

/// The file shown in the Code view: a picker when the project has several, else its path.
#[component]
fn FilePick(file: usize, files: Vec<(usize, String)>) -> Element {
    let mut state = use_context::<State>();
    if files.len() <= 1 {
        let path = files.first().map(|f| f.1.clone()).unwrap_or_default();
        return rsx! { span { class: "path", "{path}" } };
    }
    rsx! {
        select { value: "{file}", onchange: move |e| { if let Ok(id) = e.value().parse::<usize>() { state.code_file.set(Some(id)); } },
            for (id, path) in files.iter() {
                option { value: "{id}", selected: *id == file, "{path}" }
            }
        }
    }
}

pub fn item_kind_color(it: &Item) -> &'static str {
    match it.kind {
        ItemKind::Function => node_color(if it.fn_info().map(|f| f.is_main).unwrap_or(false) { NodeKind::Main } else { NodeKind::Function }),
        ItemKind::Method => node_color(NodeKind::Method),
        ItemKind::Struct => node_color(NodeKind::Struct),
        ItemKind::Enum => node_color(NodeKind::Enum),
        ItemKind::Trait => node_color(NodeKind::Trait),
        ItemKind::TypeAlias => node_color(NodeKind::TypeAlias),
        ItemKind::Const | ItemKind::Static => node_color(NodeKind::Const),
        ItemKind::Module => node_color(NodeKind::Module),
        ItemKind::Impl => node_color(NodeKind::Impl),
    }
}

#[component]
fn ItemBlock(id: usize, hover: Option<Span>, sel_span: Option<Span>, hl: Vec<Resolved>) -> Element {
    let mut state = use_context::<State>();
    let Some(p) = state.project.read().clone() else { return rsx! {} };
    let it = p.item(id);
    let key = format!("i{}", id);
    let open = state.open_blocks.read().contains(&key);
    let color = item_kind_color(it);
    let span = it.span;
    let is_hover = hover.map(|h| h == span || (!open && contains(&span, &h))).unwrap_or(false);
    let is_nar = hl.iter().any(|r| (!r.inner && r.item == Some(id)) || (r.inner && !open && contains(&span, &r.span)));
    let is_sel = *state.selected.read() == Some(id);
    let (children_items, has_body): (Vec<usize>, bool) = match &it.extra {
        ItemExtra::Impl(i) => (i.methods.clone(), true),
        ItemExtra::Trait(t) => (t.methods.clone(), true),
        ItemExtra::Fn(f) => (vec![], f.blocks.is_some()),
        _ => (vec![], false),
    };
    let chips: Vec<(String, String)> = match &it.extra {
        ItemExtra::Struct(s) => s.fields.iter().map(|f| (f.name.clone(), f.ty.clone())).collect(),
        ItemExtra::Enum(e) => e.variants.iter().map(|v| (v.name.clone(), v.fields.iter().map(|f| f.ty.clone()).collect::<Vec<_>>().join(", "))).collect(),
        _ => vec![],
    };
    let title = match it.kind {
        ItemKind::Impl => it.name.clone(),
        _ => it.name.clone(),
    };
    let sig_rest = it.signature.clone();
    // a short `///` line is the item's title; the rest of its head gets small, details on hover
    let note = iwr_core::views::short_doc_line(it.doc.as_deref());
    let doc = it.doc.as_ref().and_then(|d| d.lines().next().map(|l| l.to_string())).filter(|_| note.is_none());
    let n_children = it.fn_info().and_then(|f| f.blocks.as_ref()).map(|b| b.children.len()).unwrap_or(children_items.len());
    let key2 = key.clone();
    let expandable = has_body && n_children > 0;
    let blocks = it.fn_info().and_then(|f| f.blocks.clone());
    let fn_badges: Vec<String> = it.fn_info().map(|f| {
        let mut b = Vec::new();
        if f.returns_result { b.push("Result".into()); }
        if f.returns_option { b.push("Option".into()); }
        if f.is_async { b.push("async".into()); }
        if f.is_recursive { b.push(t::code::recursive().into()); }
        b
    }).unwrap_or_default();
    rsx! {
        div { class: format!("iblk{}{}{}{}{}", if is_hover { " hl" } else { "" }, if is_sel { " sel" } else { "" }, if open { " open" } else { "" }, if is_nar { " nar" } else { "" }, if note.is_some() { " has-note" } else { "" }), style: "--c: {color}",
            div { class: "ihead",
                onmouseenter: move |_| state.hover_span.set(Some(span)),
                onclick: move |_| {
                    state.selected.set(Some(id));
                    state.selected_span.set(Some(span));
                    if expandable {
                        let mut ob = state.open_blocks.write();
                        if !ob.remove(&key2) { ob.insert(key2.clone()); }
                    }
                },
                span { class: "tag", "{it.kind.label()}" }
                if let Some(n) = &note {
                    span { class: "note", title: "{sig_rest}", "{n}" }
                    span { class: "name small", "{title}" }
                } else {
                    span { class: "name", "{title}" }
                }
                span { class: "sig", RustText { text: sig_rest.clone() } }
                for b in fn_badges.iter() { span { class: "chip fact", "{b}" } }
                if expandable {
                    span { class: "count", if open { "▾" } else { "▸ {n_children}" } }
                }
                if it.is_callable() {
                    span { class: "chip act", title: t::code::go_flow_tip(), onclick: move |e| { e.stop_propagation(); state.set_mode(Mode::ControlFlow); state.set_root(Some(id)); }, {t::code::go_flow()} }
                    span { class: "chip act", title: t::code::go_calls_tip(), onclick: move |e| { e.stop_propagation(); state.set_mode(Mode::CallTree); state.set_root(Some(id)); }, {t::code::go_calls()} }
                    span { class: "chip act", title: t::code::go_sequence_tip(), onclick: move |e| { e.stop_propagation(); state.set_mode(Mode::Sequence); state.set_root(Some(id)); }, {t::code::go_sequence()} }
                }
            }
            if let Some(d) = doc {
                div { class: "idoc", "{d}" }
            }
            if !chips.is_empty() {
                div { class: "chips",
                    for (n, t) in chips.iter() {
                        span { class: "chip var", title: "{t}", "{n}" }
                    }
                }
            }
            if open {
                div { class: "ibody",
                    if let Some(b) = blocks {
                        for c in b.children.iter() {
                            BlockView { item: id, block: Rc::new(c.clone()), hover, depth: 0, hl: hl.clone() }
                        }
                    }
                    for m in children_items.iter() {
                        ItemBlock { id: *m, hover, sel_span, hl: hl.clone() }
                    }
                }
            }
        }
    }
}

#[component]
fn BlockView(item: usize, block: Rc<Block>, hover: Option<Span>, depth: usize, hl: Vec<Resolved>) -> Element {
    let mut state = use_context::<State>();
    let key = format!("i{}/b{}", item, block.id);
    let compound = block.kind.is_compound() || !block.children.is_empty();
    let open = compound && state.open_blocks.read().contains(&key);
    let color = block_color(block.kind);
    let span = block.span;
    let is_hover = hover.map(|h| h == span || (!open && contains(&span, &h) && (h.line_start != span.line_start || h.line_end != span.line_end || true))).unwrap_or(false);
    let label = strip_label(block.kind, &block.label);
    let word = block_word(block.kind);
    let n = block.children.len();
    let key2 = key.clone();
    let project = state.project.read().clone();
    let calls: Vec<(usize, String)> = block.calls.iter().filter_map(|c| project.as_ref().map(|p| (*c, p.item(*c).name.clone()))).collect();
    let uses: Vec<String> = block.uses.iter().filter(|u| !block.defines.contains(u)).cloned().collect();
    let hover_is_child = !open && hover.map(|h| contains(&span, &h) && h != span).unwrap_or(false);
    let is_nar = hl.iter().any(|r| r.inner && r.span.file == span.file && (contains(&r.span, &span) || (!open && contains(&span, &r.span))));
    rsx! {
        div { class: format!("blk k-{}{}{}{}{}", word.replace(' ', "-").replace('?', "try"), if is_hover || hover_is_child { " hl" } else { "" }, if open { " open" } else { "" }, if is_nar { " nar" } else { "" }, if block.note.is_some() { " has-note" } else { "" }), style: "--c: {color}",
            div { class: "bhead",
                onmouseenter: move |e| { e.stop_propagation(); state.hover_span.set(Some(span)); },
                onclick: move |e| {
                    e.stop_propagation();
                    state.selected_span.set(Some(span));
                    if compound {
                        let mut ob = state.open_blocks.write();
                        if !ob.remove(&key2) { ob.insert(key2.clone()); }
                    }
                },
                if !word.is_empty() { span { class: "tag", "{word}" } }
                // the author's comment says what the block is for; the code stays one hover away
                if let Some(note) = &block.note {
                    span { class: "label note", title: "{label}", "{note}" }
                } else {
                    span { class: "label", "{label}" }
                }
                for d in block.defines.iter() { span { class: "chip def", title: t::code::defines(d), "{d}" } }
                for u in uses.iter() { span { class: "chip var", title: t::code::uses(u), "{u}" } }
                for (cid, name) in calls.iter() {
                    { let cid = *cid; rsx! { span { class: "chip call", title: t::code::open(name), onclick: move |e| { e.stop_propagation(); state.open_in_code(cid); }, "→ {name}" } } }
                }
                if compound {
                    span { class: "count", if open { "▾" } else { "▸ {n}" } }
                }
            }
            if open {
                div { class: "bbody",
                    for c in block.children.iter() {
                        BlockView { item, block: Rc::new(c.clone()), hover, depth: depth + 1, hl: hl.clone() }
                    }
                }
            }
        }
    }
}
