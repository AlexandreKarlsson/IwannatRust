## Views and layout
@ flow:iwr-core::views::build
! iwr-core::views::build
build is the only door into the views module. The UI calls it with a mode and options, and gets a Graph with positioned nodes back.
! iwr-core::views::build `match mode`
One match, one builder per mode: call tree, control flow, architecture, branch tree, structure, types, error flow.
! iwr-core::views::build `Mode::Code => Graph::default(),` `Graph::default()` in `Mode::Code => Graph::default(),`
Code is the exception: the Code view is drawn by the UI from the block trees, so it gets an empty graph.
! iwr-core::views::build `Mode::Diagram =>` `Graph { note: Some(tv::note_diagram(opts.lang).into())`
And Diagram is the other exception: a diagram does not come from the project at all, it comes from the codecast. We get to that in two parts.
sp: And who decides where each box goes on the screen?
@ flow:iwr-core::layout::layered
Every builder ends in the layout engine. layered takes boxes with sizes and edges, and returns coordinates and edge routes. No external crate, so it runs in wasm too.
! iwr-core::layout::layered `for e in edges` `for start in 0..n`
First, connected components. Nodes that nothing links to should not wander into the middle of a graph that is about something else.
! iwr-core::layout::layered `if ncomp > 1` `for c in 0..ncomp` `results.push(layered_component(&sub_nodes, &sub_edges, opts)`
With more than one component, each is laid out alone, biggest first, and the results are packed into rows so a wide graph stays roughly square.
! iwr-core::layout::layered `layered_component(nodes, edges, opts)`
With one component, the real work is layered_component: the classic Sugiyama recipe, in five steps.
@ code:iwr-core::layout::layered_component
! iwr-core::layout::layered_component `// cycle removal: DFS, reverse back edges` .. `state[u] = 2; }`
Reading it as code. Step one, break cycles: a depth-first search finds back edges and reverses them, so the graph becomes a DAG.
! iwr-core::layout::layered_component `// longest path layering` .. `rank_of(u, &preds, &mut rank); }`
Step two, longest-path layering: every node goes one layer below its deepest predecessor.
! iwr-core::layout::layered_component `// ---- virtual nodes: split edges spanning more than one` .. `layers[vn[u].rank].push(u); }`
Step three, virtual nodes: an edge that skips layers is split, so the ordering step can route it around real boxes.
sp: Why would the order of boxes inside one layer matter?
! iwr-core::layout::layered_component `// ordering: barycenter sweeps` .. `transpose(&mut layers, &vpreds, &vsuccs, &mut pos);`
Step four, barycenter sweeps: each layer is sorted by the average position of its neighbours, downwards then upwards, a few times, to reduce crossings.
! iwr-core::layout::layered_component `// coordinates` .. `y += h + gaps[li]; }`
Step five, coordinates: positions along the cross axis with a relaxation pass, then layers along the main axis. Horizontal mode just swaps the axes.
? Why not use graphviz?
  Because the layout has to run in the browser, in WebAssembly, with no system binaries and no JavaScript dependency. A few hundred lines of Rust do the job for graphs of this size, and the same code gives the command line and the UI identical pictures.
