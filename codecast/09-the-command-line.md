## The command line and the server
@ calls:iwr::main
! iwr::main
The codecast binary (the iwr crate) is one match over subcommands, and the call tree shows what each one reaches: serve, analyze, export, brief, guide, speak, check, summary.
! iwr::main `let cli = Cli::parse();`
= iwr::main `Cli::parse()`
clap parses the arguments into a Cli value; the derive on the enum is the whole argument parser.
! iwr::main `Cmd::Brief { path, only, no_body, no_overview, guide } =>` `print!("{}", iwr_core::brief::build(&p, &iwr_core::brief::`
brief analyzes the project and prints the compact text a writer reads: types, traits, then every function with its block lines. With the guide flag, the writing guide comes first.
! iwr::main `Cmd::Check { path, script, fix } =>` `ok &= check_cast(&p, c)?;` iwr::check_cast
check analyzes, parses the script, and asks script check for every ref that does not resolve. Then it looks for missing audio files and for words the voice would mispronounce.
sp: So I could run that check on every commit?
! iwr::main `if ok` `std::process::exit(1)`
Yes: exit code one when anything is wrong, so a codecast can be checked in CI like a test.
@ flow:iwr::serve::serve
serve is the command you use most. It analyzes the project once, loads the codecast next to it, and starts the web server.
! iwr::serve::serve `let script = script.or_else(|| crate::codecast::locate(&path` `crate::codecast::locate(&path)`
No script given? locate looks for a codecast directory, then a codecast file, next to the project. So a project with its codecast next to it needs no flags.
! iwr::serve::serve `reanalyze(&shared, true)` `let server = axum::serve(listener, app).into_future();`
The script is checked at startup too, and problems are printed on stderr, but the server starts anyway: a broken ref should not stop you from looking at the code.
sp: If I edit the code while the tour is open, do I restart the server?
! iwr::serve::serve `rt.block_on(async move`
= iwr::serve::serve `watch_root(&shared)`
No. Inside the async block, a file watcher: when a Rust file changes, the project is analyzed again and the browser picks the new version up on its next poll. Edit, save, look.
? What does the browser poll?
  A version number. The UI asks the server every second and a half for the current version; when it changes, it fetches the project JSON again and re-applies the current cue. The page never reloads, so the codecast keeps its place while you edit the code it talks about.
