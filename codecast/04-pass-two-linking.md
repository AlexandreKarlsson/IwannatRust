## Pass two: linking
@ flow:iwr-core::resolve::finish
! iwr-core::resolve::finish
finish is pass two, and it is long because this is where everything gets linked: impl blocks to their types, fields to the types they mention, calls to the functions they call.
! iwr-core::resolve::finish `let ix = build_index(&project);`
First an index: every type, function and method by name, so the lookups below are cheap.
! iwr-core::resolve::finish `for id in 0..n`#1
The first loop is about impl blocks. For each one, the target type and the trait are resolved by name, and every method learns who owns it.
! iwr-core::resolve::finish `if let (Some(t), Some(tr)) = (target_id, trait_id)` `project.type_rels.push(TypeRel { from: t, to: tr, kind:`
When both the type and the trait resolve, that is an Implements relation, and the Types view draws it as a dashed arrow.
! iwr-core::resolve::finish `for id in 0..n`#3
The third loop reads field types. A struct field of type Vec of Task links the struct to Task: that becomes a Contains edge.
sp: The types are linked now. But which function calls which?
! iwr-core::resolve::finish `for (i, FnBody { item, file, body }) in bodies.iter().enumerate()`
Now the bodies. This loop is the heart of the analyzer: every function body goes to the front end of its language, which for Rust is a CallVisitor.
@ flow:iwr-core::lang::rust::body::analyze
! iwr-core::lang::rust::body::analyze `let mut v = CallVisitor` `v.visit_block(block);`#1 `v.visit_block(block);`#2
= iwr-core::lang::rust::body::analyze `` // two passes: the first fills the `?`/unwrap/await span sets, the second attributes them to edges ``
Notice the body is visited twice. The first walk only collects where the question marks, unwraps and awaits are; the second attributes them to the calls, so an edge knows it was propagated with a question mark.
? How does it know which function a call points at?
  By name, with hints. Same module first, then self dot something goes to the owner type, then the types in the signature and in the fields are tried, then anything unique with that name. It is not the compiler, so it can be wrong on ambiguous names, but it needs no cargo build and works on a single file.
sp: Once the calls are known, is a function finished?
! iwr-core::lang::rust::body::analyze `let cfg = super::cfg::build(block, file, &v.edges, fn_span, source);` `let blocks = super::blocks::build(sig, block, file, &v.edges, fn_span, source);`
Not yet. With the calls known, two more pictures are built per function: the control-flow graph, and the block tree you see in the Code view.
@ flow:iwr-core::resolve::finish
! iwr-core::resolve::finish `for (item, cfg, blocks, stats, body_lines) in cfgs`
Then the facts land in each function's FnInfo: its CFG, its blocks, how many loops, branches, question marks, whether it recurses.
! iwr-core::resolve::finish `for (_, paths) in &use_paths` `project.external_crates = ext`
Last, the use paths tell which external crates the project depends on. The Project is complete. Let's look at what is in it.
