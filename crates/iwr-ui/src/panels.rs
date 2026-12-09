//! Top bar, sidebar (item tree), details/source panel, guide bar.

use crate::i18n::{core_lang, t};
use crate::icons::{self, IconButton};
use crate::State;
use dioxus::prelude::*;
use iwr_core::model::{ItemExtra, ItemKind, ModuleId, Project};
use iwr_core::views::{self, Mode, NodeKind};

#[component]
pub fn TopBar() -> Element {
    let mut state = use_context::<State>();
    let mode = *state.mode.read();
    let name = state.project.read().as_ref().map(|p| p.name.clone()).unwrap_or_default();
    let has_guide = state.script.read().is_some();
    let has_diagram = state.diagram.read().is_some();
    let search = state.search.read().clone();
    let views_open = *state.views_open.read() || mode != Mode::Code;
    let show_source = *state.show_source.read();
    let sidebar_open = *state.sidebar_open.read();
    let settings_open = *state.settings_open.read();
    let generate_open = *state.generate_open.read();
    // a page hides the views: no view tab is active
    let page_open = settings_open || generate_open;
    let live = *state.live.read();
    let (to_record, recording, stale) = crate::generate::badge(&state);
    let tour_on = *state.tour.read() && has_guide && *state.playing.read();
    let cl = core_lang();
    rsx! {
        div { class: "topbar",
            IconButton { name: "panel", tip: t::panels::top_sidebar_tip().to_string(), active: sidebar_open, onclick: move |_| { let v = *state.sidebar_open.read(); state.sidebar_open.set(!v); state.save_layout(); } }
            div { class: "brand", icons::Logo { size: 24 } "IwannatRust" span { "{name}" } }
            div { class: "tabs",
                IconButton { name: "code", tip: Mode::Code.description_in(cl).to_string(), active: mode == Mode::Code && !page_open, text: Mode::Code.label_in(cl), onclick: move |_| { state.close_pages(); state.set_mode(Mode::Code); state.views_open.set(false); } }
                button { class: if views_open { "active" } else { "" }, title: t::panels::top_views_tip(), onclick: move |_| { let v = *state.views_open.read(); state.views_open.set(!v); },
                    if views_open { {t::panels::top_views_open()} } else { {t::panels::top_views_closed()} }
                }
                if views_open {
                    for m in Mode::GRAPHS {
                        button { class: if m == mode && !page_open { "ibtn view active" } else { "ibtn view" }, "data-tip": t::panels::top_view_tip(m.label_in(cl), m.description_in(cl)), "aria-label": m.label_in(cl),
                            onclick: move |_| { state.close_pages(); state.set_mode(m) },
                            img { class: "ico", src: icons::uri(icons::for_mode(m)), width: "18", height: "18", alt: "", draggable: false }
                        }
                    }
                    if has_diagram {
                        button { class: if mode == Mode::Diagram && !page_open { "ibtn view active" } else { "ibtn view" }, "data-tip": t::panels::top_view_tip(Mode::Diagram.label_in(cl), Mode::Diagram.description_in(cl)), "aria-label": Mode::Diagram.label_in(cl),
                            onclick: move |_| { state.close_pages(); state.set_mode(Mode::Diagram) },
                            img { class: "ico", src: icons::uri("diagram"), width: "18", height: "18", alt: "", draggable: false }
                        }
                    }
                }
            }
            if mode == Mode::Code {
                IconButton { name: "split", tip: t::panels::top_split_tip().to_string(), active: show_source, onclick: move |_| { let v = *state.show_source.read(); state.show_source.set(!v); state.save_settings(); } }
            }
            div { class: "spacer" }
            input { r#type: "text", placeholder: t::panels::top_search(), value: "{search}", oninput: move |e| state.search.set(e.value()) }
            div { class: "sep" }
            IconButton { name: "codecast", tip: if has_guide { t::panels::top_stop_tip().to_string() } else { t::panels::top_play_tip().to_string() }, active: has_guide, text: if has_guide { t::panels::top_stop().to_string() } else { t::panels::top_codecast().to_string() },
                onclick: move |_| { if has_guide { state.stop_script() } else { state.start_codecast() } } }
            IconButton { name: "tour", tip: t::panels::top_tour_tip().to_string(), active: tour_on, onclick: move |_| { state.close_pages(); state.start_tour() } }
            if live {
                button { class: if generate_open { "ibtn tip-left gen-btn active" } else { "ibtn tip-left gen-btn" }, "data-tip": if recording.is_some() { t::panels::top_gen_running().to_string() } else if stale > 0 { t::panels::top_gen_stale(stale) } else if to_record > 0 { t::panels::top_gen_todo(to_record) } else { t::panels::top_gen_idle().to_string() }, "aria-label": t::panels::top_gen_label(),
                    onclick: move |_| { state.close_pages(); state.generate_open.set(!generate_open); },
                    img { class: "ico", src: icons::uri("voice"), width: "16", height: "16", alt: "", draggable: false }
                    span { {t::panels::top_generate()} }
                    if let Some(pct) = recording {
                        span { class: "gen-ring", style: "--p:{pct}" }
                    } else if stale > 0 {
                        span { class: "gen-dot warn", "↻{stale}" }
                    } else if to_record > 0 {
                        span { class: "gen-dot", "{to_record}" }
                    }
                }
            }
            if live && state.has_other_casts() {
                IconButton { name: "map", tip: t::panels::top_map_tip().to_string(), active: *state.map_open.read(), onclick: move |_| { if *state.map_open.read() { state.map_open.set(false) } else { state.open_map() } } }
            }
            crate::i18n::LangPicker { compact: true }
            IconButton { name: "question", tip: t::panels::top_help_tip().to_string(), active: *state.welcome_open.read(), onclick: move |_| { state.close_pages(); state.welcome_open.set(true); } }
            IconButton { name: "settings", tip: t::panels::top_settings_tip().to_string(), active: settings_open, onclick: move |_| { state.close_pages(); state.settings_open.set(!settings_open); } }
        }
    }
}

fn kind_color(it: &iwr_core::model::Item) -> &'static str {
    use crate::theme::node_color;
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
pub fn Sidebar() -> Element {
    let mut state = use_context::<State>();
    let _scope = *state.scope.read();
    let project = state.project.read().clone();
    let Some(p) = project else {
        return rsx! { div { class: "sidebar", style: "width:10vw", div { class: "status", {t::panels::side_loading()} } } };
    };
    let search = state.search.read().to_lowercase();
    let selected = *state.selected.read();
    let show_tests = state.flags.read().tests;
    let mut order: Vec<ModuleId> = Vec::new();
    fn visit(p: &Project, m: ModuleId, out: &mut Vec<ModuleId>) {
        out.push(m);
        for c in &p.module(m).children {
            visit(p, *c, out);
        }
    }
    visit(&p, 0, &mut order);
    let w = *state.sidebar_w.read();
    let files_tab = *state.files_tab.read();
    rsx! {
        div { class: "sidebar", style: "width:{w * 100.0:.2}vw",
            div { class: "sbtabs",
                button { class: if files_tab { "small active" } else { "small" }, onclick: move |_| state.files_tab.set(true), {t::panels::side_files()} }
                button { class: if !files_tab { "small active" } else { "small" }, onclick: move |_| state.files_tab.set(false), {t::panels::side_items()} }
            }
            if files_tab {
                FileTree {}
            }
            for m in order {
                if !files_tab {
                  {
                    let module = p.module(m);
                    let items: Vec<&iwr_core::model::Item> = module.items.iter().map(|i| p.item(*i))
                        .filter(|i| i.kind != ItemKind::Method)
                        .filter(|i| show_tests || !i.fn_info().map(|f| f.is_test).unwrap_or(false))
                        .filter(|i| search.is_empty() || i.name.to_lowercase().contains(&search) || matches!(&i.extra, ItemExtra::Impl(ii) if ii.methods.iter().any(|m| p.item(*m).name.to_lowercase().contains(&search))))
                        .collect();
                    let mpath = module.path.clone();
                    let scoped = *state.scope.read() == Some(m);
                    rsx! {
                        if !items.is_empty() {
                            div { class: if scoped { "mod scoped" } else { "mod" }, title: t::panels::side_scope_tip(),
                                onclick: move |_| { let mut st = state; st.set_scope(if scoped { None } else { Some(m) }); },
                                "{mpath}"
                            }
                            for it in items {
                                SidebarItem { id: it.id, selected, nested: false }
                                {
                                    let methods: Vec<usize> = match &it.extra {
                                        ItemExtra::Impl(ii) => ii.methods.clone(),
                                        ItemExtra::Trait(t) => t.methods.clone(),
                                        _ => vec![],
                                    };
                                    rsx! {
                                        for mid in methods {
                                            if search.is_empty() || p.item(mid).name.to_lowercase().contains(&search) {
                                                SidebarItem { id: mid, selected, nested: true }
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
    }
}

/// Directory tree of the analyzed files. Click a file to open it in the Code view.
#[component]
fn FileTree() -> Element {
    let mut state = use_context::<State>();
    let Some(p) = state.project.read().clone() else { return rsx! {} };
    // the file being shown: Code view file, else the file of the selected item / span
    let current = if *state.mode.read() == Mode::Code {
        (*state.code_file.read()).or_else(|| (*state.selected.read()).map(|id| p.item(id).span.file))
    } else {
        (*state.selected_span.read()).map(|s| s.file).or_else(|| (*state.selected.read()).map(|id| p.item(id).span.file))
    };
    // files targeted by the current codecast cue
    let nar_files: std::collections::HashSet<usize> = state.hl.read().iter().map(|r| r.span.file).collect();
    // and the folders it names
    let nar_dirs = state.hl_dirs.read().clone();
    let closed = state.closed_dirs.read().clone();
    // build (depth, name, is_dir, file id, dir path) rows in tree order
    #[derive(Default)]
    struct Dir { files: Vec<(String, usize)>, dirs: std::collections::BTreeMap<String, Dir> }
    let mut root = Dir::default();
    for f in &p.files {
        let mut parts: Vec<&str> = f.path.split('/').collect();
        let name = parts.pop().unwrap_or("").to_string();
        let mut d = &mut root;
        for part in parts {
            d = d.dirs.entry(part.to_string()).or_default();
        }
        d.files.push((name, f.id));
    }
    fn rows(d: &Dir, depth: usize, path: &str, closed: &std::collections::HashSet<String>, out: &mut Vec<(usize, String, bool, Option<usize>, String)>) {
        for (name, sub) in &d.dirs {
            let dp = if path.is_empty() { name.clone() } else { format!("{}/{}", path, name) };
            out.push((depth, name.clone(), true, None, dp.clone()));
            if !closed.contains(&dp) {
                rows(sub, depth + 1, &dp, closed, out);
            }
        }
        let mut files = d.files.clone();
        files.sort();
        for (name, id) in files {
            let fp = if path.is_empty() { name.clone() } else { format!("{}/{}", path, name) };
            out.push((depth, name, false, Some(id), fp));
        }
    }
    let mut list = Vec::new();
    rows(&root, 0, "", &closed, &mut list);
    let n_items = |fid: usize| p.items.iter().filter(|i| i.span.file == fid && i.kind != ItemKind::Method).count();
    rsx! {
        div { class: "ftree",
            for (depth, name, is_dir, fid, dp) in list {
                {
                    let pad = 6 + depth * 14;
                    if is_dir {
                        let is_closed = closed.contains(&dp);
                        let cls = if nar_dirs.contains(&dp) { "frow dir nar" } else { "frow dir" };
                        let dp2 = dp.clone();
                        rsx! {
                            div { class: "{cls}", id: "ft-{dp}", style: "padding-left:{pad}px", onclick: move |_| {
                                    let mut c = state.closed_dirs.write();
                                    if !c.remove(&dp2) { c.insert(dp2.clone()); }
                                },
                                span { class: "fic", if is_closed { "▸ 📁" } else { "▾ 📂" } }
                                span { "{name}" }
                            }
                        }
                    } else {
                        let id = fid.unwrap();
                        let f = p.file(id);
                        let count = if f.is_code() { n_items(id) } else { 0 };
                        let icon = match f.lang { Some(l) => l.icon(), None => if name.ends_with(".toml") { "⚙️" } else if name.ends_with(".md") { "📝" } else if name.ends_with(".txt") { "🎙️" } else if !f.text { "📦" } else { "📄" } };
                        let cls = format!("frow file{}{}{}", if current == Some(id) { " sel" } else { "" }, if nar_files.contains(&id) { " nar" } else { "" }, if f.is_code() { "" } else { " other" });
                        rsx! {
                            div { class: "{cls}", id: "ft-{dp}", style: "padding-left:{pad}px", title: if f.is_code() { t::panels::side_file_items(count) } else { name.clone() },
                                onclick: move |_| { state.code_file.set(Some(id)); state.set_mode(Mode::Code); state.selected.set(None); state.selected_span.set(None); },
                                span { class: "fic", "{icon}" }
                                span { "{name}" }
                                if f.is_code() { span { class: "fcount", "{count}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn SidebarItem(id: usize, selected: Option<usize>, nested: bool) -> Element {
    let mut state = use_context::<State>();
    let Some(p) = state.project.read().clone() else { return rsx! {} };
    let it = p.item(id);
    let color = kind_color(it);
    let label = if it.kind == ItemKind::Impl { it.name.clone() } else { it.name.clone() };
    let title = it.signature.clone();
    rsx! {
        div {
            class: format!("item{}{}", if selected == Some(id) { " sel" } else { "" }, if nested { " nested" } else { "" }),
            title: "{title}",
            onclick: move |_| state.select_item(id),
            ondoubleclick: move |_| {
                let callable = state.project.read().as_ref().map(|p| p.item(id).is_callable()).unwrap_or(false);
                if callable {
                    state.set_mode(Mode::ControlFlow);
                    state.set_root(Some(id));
                }
            },
            span { class: "k", style: "background:{color}", "{it.kind.label()}" }
            span { "{label}" }
        }
    }
}

#[component]
pub fn Details() -> Element {
    let mut state = use_context::<State>();
    let project = state.project.read().clone();
    let selected = *state.selected.read();
    let span = *state.selected_span.read();
    let Some(p) = project else { return rsx! { div { class: "details" } } };
    let info = selected.map(|id| views::item_info_in(&p, id, crate::i18n::core_lang()));
    let item_span = selected.map(|id| p.item(id).span);
    let file = span.or(item_span).map(|s| s.file);
    let mode = *state.mode.read();
    let hl_refs = state.hl.read().clone();
    let code_mark = *state.code_mark.read();

    // scroll the highlighted line into view when the span changes
    use_effect(move || {
        if let Some(s) = *state.selected_span.read() {
            state.scroll_to(&format!("L{}", s.line_start));
        }
    });

    let dw = *state.details_w.read();
    // the file's widest line (`--cols`): a `+ view` cue leaves the panel room for it
    let cols = file.map(|f| crate::source::lines_style(&crate::source::shaded(&p, f))).unwrap_or_default();
    rsx! {
        div { class: "details", style: "width:{dw * 100.0:.2}vw; {cols}",
            div { class: "info",
                if let Some(info) = &info {
                    h3 { "{info.title} " span { class: "pill", "{info.kind}" } }
                    div { class: "sig", crate::source::RustText { text: info.signature.clone() } }
                    if let Some(d) = &info.doc { div { class: "doc", "{d}" } } else { div { "{info.summary}" } }
                    div { for f in info.facts.iter() { span { class: "pill", "{f}" } } }
                    if !info.params.is_empty() {
                        h4 { if info.kind == "struct" { {t::panels::details_fields()} } else if info.kind == "enum" { {t::panels::details_variants()} } else if info.kind == "trait" { {t::panels::details_methods()} } else { {t::panels::details_parameters()} } }
                        table { for pa in info.params.iter() { tr { td { class: "n", "{pa.name}" } td { class: "ty", crate::source::RustText { text: pa.ty.clone() } } } } }
                    }
                    if let Some(r) = &info.ret { h4 { {t::panels::details_returns()} } div { class: "sig", crate::source::RustText { text: r.clone() } } }
                    if !info.calls.is_empty() {
                        h4 { {t::panels::details_calls()} }
                        div { class: "links", for (id, l) in info.calls.iter() { {let id = *id; rsx!{ a { onclick: move |_| state.select_item(id), "{l}" } }} } }
                    }
                    if !info.called_by.is_empty() {
                        h4 { {t::panels::details_called_by()} }
                        div { class: "links", for (id, l) in info.called_by.iter() { {let id = *id; rsx!{ a { onclick: move |_| state.select_item(id), "{l}" } }} } }
                    }
                    if !info.related.is_empty() {
                        h4 { {t::panels::details_related()} }
                        div { class: "links", for (id, l) in info.related.iter() { {let id = *id; rsx!{ a { onclick: move |_| state.select_item(id), "{l}" } }} } }
                    }
                    if let Some(id) = selected {
                        if p.item(id).is_callable() && p.item(id).fn_info().map(|f| f.cfg.is_some()).unwrap_or(false) {
                            div { style: "margin-top:8px; display:flex; gap:4px",
                                button { class: "small", onclick: move |_| { state.set_mode(Mode::ControlFlow); state.set_root(Some(id)); }, {t::panels::details_control_flow()} }
                                button { class: "small", onclick: move |_| { state.set_mode(Mode::BranchTree); state.set_root(Some(id)); }, {t::panels::details_branches()} }
                                button { class: "small", onclick: move |_| { state.set_mode(Mode::CallTree); state.set_root(Some(id)); }, {t::panels::details_call_tree()} }
                                button { class: "small", onclick: move |_| { state.set_mode(Mode::Sequence); state.set_root(Some(id)); }, {t::panels::details_sequence()} }
                                if mode != Mode::ControlFlow {
                                    button { class: "small", onclick: move |_| state.start_builtin_guide(Some(id)), {t::panels::details_from_here()} }
                                }
                            }
                        }
                    }
                } else {
                    div { class: "status", {t::panels::details_empty()} }
                }
            }
            div { class: "source", onmouseleave: move |_| state.hover_span.set(None),
                if let Some(f) = file {
                    {
                        let sf = p.file(f);
                        let shaded = crate::source::shaded(&p, f);
                        let hl = span.filter(|s| s.file == f);
                        let fn_span = item_span.filter(|s| s.file == f);
                        let path = sf.path.clone();
                        rsx! {
                            div { class: "path", "{path}" }
                            div { class: "lines", style: crate::source::lines_style(&shaded),
                            for (i, line) in sf.content.lines().enumerate() {
                                {
                                    let ln = i + 1;
                                    let is_hl = hl.map(|s| s.contains_line(ln)).unwrap_or(false) || hl_refs.iter().any(|r| r.inner && r.span.file == f && r.span.contains_line(ln));
                                    let in_fn = fn_span.map(|s| s.contains_line(ln)).unwrap_or(false);
                                    let mark = crate::source::mark_range(code_mark, f, ln, line.chars().count());
                                    rsx! {
                                        div { class: format!("line{}{}", if is_hl { " hl" } else { "" }, if in_fn { " fn" } else { "" }), id: "L{ln}",
                                            onmouseenter: move |_| state.hover_span.set(Some(iwr_core::model::Span { file: f, line_start: ln, col_start: 1, line_end: ln, col_end: 1 })),
                                            {crate::source::line_body(&shaded, ln, mark)}
                                        }
                                    }
                                }
                            }
                            }
                        }
                    }
                } else {
                    div { class: "path", {t::panels::details_source()} }
                }
            }
        }
    }
}

