## Pass one: parsing
@ flow:iwr-core::parse::collect
! iwr-core::parse::collect
collect is pass one. It gets the file list and returns a Collected: the Project so far, plus the function bodies kept aside for pass two.
! iwr-core::parse::collect `let mut project = Project { name: name.to_string(), root:` `let mut ctx = Ctx { project: &mut project, bodies: vec![],`
First, an empty Project and a context around it. The context tracks the module tree and collects the bodies.
! iwr-core::parse::collect `for (path, content) in files`
Then one loop over the files. Every file becomes a SourceFile, whether it is Rust or not, so the UI can show a Cargo.toml too.
! iwr-core::parse::collect `if let Some(l) = lang`
Files in a language it can read are set aside as sources. The others are only listed.
sp: Does IwannatRust write its own Rust parser?
@ flow:iwr-core::lang::rust::items::collect
! iwr-core::lang::rust::items::collect `match syn::parse_file(&content)`
= iwr-core::lang::rust::items::collect `syn::parse_file(&content)`
No. Each language has its own front end, and for Rust the parser is syn, the same crate procedural macros use. parse_file turns the text into a syntax tree, or an error with a line number.
! iwr-core::lang::rust::items::collect `Err(e) =>` `ctx.project.diagnostics.push` `continue`
A file that does not parse is not fatal: the error goes into the diagnostics list and the loop continues. A half-broken project still gets a picture.
? What is syn?
  syn is the Rust parser library that procedural macros are built on. Give it source text, it gives back a typed syntax tree: items, expressions, patterns, with spans. IwannatRust walks that tree instead of writing its own parser, which is why it handles all of Rust's syntax.
! iwr-core::lang::rust::items::collect `let mpath = crate_named(module_path(&path), &path, &names);` `let mid = ctx.module_for(&mpath);`
= iwr-core::lang::rust::items::collect `module_path(&path)`
Next, the file path becomes a module path: `src/parser.rs` turns into the module parser. module_for finds or creates that module in the tree.
sp: So now we know every function, but not yet what it does?
! iwr-core::lang::rust::items::collect `collect_items(ctx, &ast.items, mid, &mpath, file)`
Exactly. Finally collect_items walks the items of the file: functions, structs, enums, traits, impl blocks, and nested modules, recursively. Function bodies are stored, not analyzed yet.
@ flow:iwr-core::parse::collect
! iwr-core::parse::collect `let Ctx { bodies, use_paths, rels, .. } = ctx;` `Collected { project, bodies, use_paths, rels }`
At the end, the context is taken apart and the bodies travel on to pass two, where the real linking happens.
