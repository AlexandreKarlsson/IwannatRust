## The player
```mermaid
graph LR
  analyzer[🧠 analyzer] --> model[(model)] --> views[views] --> player[🖥️ player]
  script[📜 script] --> player
  player -->|glows and speaks| you[🙂 you]
```
@ flow:iwr-ui::player::State::apply_cue_staged
! iwr-ui::player::State::apply_cue_staged
On the browser side, every step of a codecast ends in apply_cue. It is the whole contract between a script and the screen.
sp: And when I step backwards, how does a moved box get back?
! iwr-ui::player::State::apply_cue_staged `let ops: Vec<iwr_core::diagram::Op> = self` `self.diagram_ops.set(ops)`
First the diagram ops: every greater-than line of the part up to this cue, in order. Replaying from the first cue is what makes stepping backwards correct for free.
! iwr-ui::player::State::apply_cue_staged `self.apply_directives(&p, show.as_deref(), cue.hl.as_ref(), cue.code.as_deref())`
Then the cue's three directives go to apply_directives.
@ flow:iwr-ui::player::State::apply_directives
apply_directives is a bigger function with three sections: the view, the highlights, the camera.
! iwr-ui::player::State::apply_directives `let (mode, r) = script::parse_show(show);` `self.mode.set(m)`
The at sign is split into a view and a ref. A different view switches the mode, which rebuilds the graph on the next render.
! iwr-ui::player::State::apply_directives `if m == Mode::Diagram` `let d = self.find_diagram(r);`
A diagram ref picks a block from the current part; any other ref is resolved against the project and becomes the root, the scope, or the open file, depending on the view.
sp: In a diagram, why not look the names up in the code like everything else?
! iwr-ui::player::State::apply_directives `if let Some(refs) = hl` `let in_diagram = matches!(*self.mode.read(), Mode::Diagram | Mode::Chart | Mode::Scene);` `let resolved: Vec<Resolved>`
The bang refs: in a diagram they are node ids and stay as strings; elsewhere they resolve to spans. Resolving by name in a diagram would select a function that happens to share a node's name.
@ flow:iwr-ui::player::State::camera
! iwr-ui::player::State::camera `let graph = self.build_graph();` `let lit: Vec<&iwr_core::views::VNode>` `if let Some(n) = lit.first()`
Last, the camera. The graph is built, the first glowing node is found, and the view is fitted then centred on it, so the listener never has to pan.
? How does the voice know when to go on?
  In TTS mode the browser's speech synthesis fires an end event, and the player calls advance: next cue, or next part when the full tour is on. With a recording, the cue times in the script are matched against the audio position. In reading mode, a timer.
@ diagram
! analyzer model views script player you
And that is the loop: the analyzer builds the model, the views draw it, a script points at it, the player glows and speaks. Next, one last trick: the player can also film itself.
