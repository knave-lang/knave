# Project commands

## Create and upgrade a project

**`knave new <name>` creates a project in a new directory of that name.**

It writes each of these:

- `(defproject <name> :knave "<version>")`, with the compiler's own version
- a module at `src/greeting.knv` that exports a function `greeting`, which greets a name
- an entry at `src/main.knv` whose `main` prints a greeting
- a unit test at `tests/unit/greeting-tests.knv` that checks `greeting`
- an empty `tests/integration/` kept by a `.gitkeep`
- a task at `tasks/greet.knv` that greets someone by name

Then it adds three components, each on by default:

- Git: a `.gitignore` that lists `/target/`, the build directory, and `/doc/`, the folder of `knave doc --write`, and a repository from `git init`. Inside a git work tree, `new` runs no `git init`. When `git` is missing, cannot start or fails, `new` warns and still exits 0. `--skip-git` leaves out both.
- GitHub: `.github/workflows/knave.yml` and the local composite action `.github/actions/setup-knave/`, which hold no version.

  The workflow opens with a comment that says `knave upgrade` rewrites it and that the project's own steps belong in another workflow.

  After `actions/checkout@v4`, it runs `uses: ./.github/actions/setup-knave`, then `knave fmt --check`, `knave lint`, `knave build` and `knave test`.

  The action's `action.yml` runs `read-version.sh`, which reads `:knave` from `project.knv` with `awk` and `grep`, dropping each line from its first `;` outside a string, where a string may hold an escaped quote and span lines, and fails when the file records none or more than one.

  The action then installs that version with `cargo install knave --version <version> --locked` and a cache.

  A project's own workflow installs Knave the same way, with `actions/checkout@v4` and then `uses: ./.github/actions/setup-knave`.

  A `.gitattributes` at the project root holds `*.knv linguist-language=Clojure linguist-detectable=false`, so GitHub highlights `.knv` files as Clojure and its language bar does not count them.

  `--skip-github` leaves out every one of these files.

- Agent skill: the `writing-knave` skill of `skills/writing-knave/SKILL.md`, at both `.agents/skills/writing-knave/SKILL.md` and `.claude/skills/writing-knave/SKILL.md`, with the compiler's version in place of `{knave-version}`. `--skip-agent-skill` leaves it out.

The name argument is checked first: a name that is not kebab-case is `L0718`, labeled on the argument. A path that already exists, or a file that cannot be written, is a usage error, and a failed write removes what `new` wrote.

**`knave upgrade` moves a project to the running compiler's version.**

Outside a project it is a usage error.

It sets `:knave` to the compiler's version, adding the key after the project's name, below a comment that shares the name's line, when the file lacks it.

It edits the project file through the formatter, as `knave add` does, so comments stay and the file takes the formatter's layout.

Before that it visits each file that Knave owns, the two copies of the agent skill, the GitHub workflow, and the setup action's `action.yml` and `read-version.sh`, and its line in `.gitattributes`, and writes each one that changes, so it records `:knave` last.

A failed write stops the command, after it has named each file written before it, and `project.knv` keeps the old version, so the next run finishes the upgrade.

It touches no other file, and it reads only the root project file, so it never loads or fetches a library.

- A component shows when one of its files exists: the GitHub component when the workflow exists, and the agent skill when either copy of it exists.

  `.gitattributes` never counts, since a project can hold it without Knave.

  Under a shown component, a missing file, `.gitattributes` included, is written.

  A component that shows no file stays out, so one that a `--skip-` flag left out stays out, and without the workflow the command never reads or writes `.gitattributes`.

  The command never deletes a file or a line.

  A deleted copy of the skill comes back while the other copy exists, even after the deletion is committed, and git still holds the deleted text.

- Knave owns each of those files: a file that differs from this compiler's text once each CRLF line ending reads as LF, such as one that is not UTF-8, takes that text, and the command names it.

  A file that differs only in its line endings, as `core.autocrlf` checks it out, stays as it is.

  The command reads every file it would change before it writes any.

  A file that cannot be read, and a `.gitattributes` that is not UTF-8, is an error that names each such file, and the command changes no file, `project.knv` included, and exits 2.

  It keeps no edit and offers no merge, so a project's own steps belong in a file of its own, such as another workflow.

- In `.gitattributes`, the GitHub component owns each line whose pattern is `*.knv` and that sets an attribute starting with `linguist-`, and every other line stays byte for byte.

  The command replaces an owned line whole, so an attribute such as `text eol=lf` on that line is lost.

  Under the shown GitHub component, each owned line that differs from Knave's line takes that line in place, and a file with no owned line takes the line at its end, after a newline when the file lacks a final one.

  The appended line and that newline take the line ending of the file's first line, so a CRLF file stays CRLF.

  A UTF-8 byte order mark at the start of the file stays, and the first line after it may be the owned line.

- It rewrites those files whether or not git shows changes to them, and it runs no git command. An edit that was never committed is lost, and git shows each change that a rewrite makes to a committed file.
- When nothing changes, the command says so, with a help that names `cargo install knave --locked`. Otherwise it exits 0.
- It prints no `L0737`, since it clears it. A compiler older than `:knave` gets `L0736` and leaves every file as it is, so the command never lowers the version.

## Build with crates

**A project that uses crates builds through Cargo, for `:entry` and for any other file of the project.**

The crates are the project's `dependencies` and every library's, and a relative `:path` resolves from the project file that wrote it.

`build` and `run` write `Cargo.toml` and `src/main.rs` into the build directory, with an empty `[workspace]`, a package named `knave-program` and a bin named after the project with a hash of the build directory's path, so each program of a project, `:entry` or another file, builds its own binary.

They run `cargo rustc --bin <bin> --message-format=json -- --cap-lints allow`, with `--release` for a release build, and copy the project's `Cargo.lock` in and back.

A library crate writes `src/lib.rs` and names it as the `path` of a `[lib]` target in place of the bin, and Cargo builds it with `cargo rustc --lib` and the same flags.

Cargo's own build output goes to one target directory per user: `CARGO_TARGET_DIR` when it is set, or else `$XDG_CACHE_HOME/knave/target`, or `~/.cache/knave/target` without the variable, so the programs and worktrees of one project share their built crates and keep their binaries apart by the hash in the bin's name.

`CARGO_BUILD_TARGET_DIR` counts as the user's choice too, but a `build.target-dir` in a Cargo config file does not: knave's default sets `CARGO_TARGET_DIR`, which Cargo prefers over its config files.

A `CARGO_BUILD_BUILD_DIR` or a `build.build-dir` does count: Cargo then writes the built crates to that directory, and only the finished programs reach the shared one.

A relative `XDG_CACHE_HOME` is ignored, as the XDG specification asks.

With no cache directory at all, Cargo keeps its target in the build directory.

Cargo builds one project at a time in the shared directory, and a second build waits for the first and prints `note: waiting for another build in` the directory.

Each build also holds a lock on its own generated crate, `build.lock` in that crate's directory, from writing the crate until it copies the binary out, so two commands that build the same crate at once take turns, and the second prints the same note with the crate's directory.

- The default shared directory keeps at most 10 GB.

  Each build through Cargo removes what no longer belongs there, before the build starts and again after it ends, without a command from the user.

  Up to 10 GB, a program's own output stays while its build directory exists, and a crate's output stays while the last build of some program used it.

  Past 10 GB, the crates that only deleted projects used go first, then the output of the program built longest ago, with each crate that no other kept program uses.

  Output that no build recorded, such as an earlier version's or a temporary directory that a stopped rustc left in `deps/`, goes once it is ten minutes old.

  A crate file that Cargo names without a hash, such as a `cdylib`'s, stays, and the next build of a crate of that name replaces it.

  A program that a command is building now, or is about to build, keeps its output and its crates even past the limit, so the directory can hold more until a later build.

  A build measures the directory only when there can be something to remove: a build wrote to the directory since the last removal, a project was deleted since then, or that removal left more than 10 GB or output that is not yet ten minutes old.

  The time of the file `knave-programs/.swept` is the time of the last removal that left neither, and its lines name the deleted projects' programs whose crates stay.

  The file `knave-programs/<profile>-<bin>` in the directory, with each `-` of the bin's name written `_`, records the program's build directory, and the crates that its last build used, each followed by the incremental data that it wrote.

- A removal holds Cargo's own lock on the directory, so a build that starts meanwhile waits for it. A build that finds another Cargo at work removes nothing and leaves the removal to a later build. A directory from `CARGO_TARGET_DIR`, `CARGO_BUILD_TARGET_DIR`, `CARGO_BUILD_BUILD_DIR` or `build.build-dir` is the user's, and knave removes nothing from it.
- With the default shared directory, a debug program is incremental and a release program is not, unless the user says otherwise.

  `CARGO_INCREMENTAL` set to `1` turns it on for both and any other value turns it off for both.

  In these cases the program's incremental data goes to `incremental/` in its build directory, through `-C incremental`, so it goes away with the project.

  Without `CARGO_INCREMENTAL`, Cargo's own settings, which are `build.incremental` and the `incremental` of a profile, in a config file or as a variable such as `CARGO_PROFILE_RELEASE_INCREMENTAL`, do not count for a debug program.

  They do count for a release program: when they turn it on, Cargo writes the program's data to `incremental/` in the shared directory, where it is part of the program's own output.

  For a `:path` crate, Cargo decides by all of these settings, in debug and release.

  The data of such a crate goes to the shared directory's `incremental/`, counts toward the 10 GB, and goes when no program is left whose last build used it.

  With the user's own target directory, Cargo decides all of this, and with only a build directory of the user's own, the data that would go to the shared directory goes there.

- Both build paths read one plan: the edition, `[profile.dev] debug = false`, and capped lints, so a program behaves the same built by rustc or by Cargo.
- A rustc error in the program maps to the source as on the direct path. An error in another crate names that crate, and a failure with no compiler message, such as a crate Cargo cannot resolve, prints Cargo's text. These, and a missing `cargo`, which the message says builds a project with crate dependencies, are environment errors.
- Entries for one crate merge into one manifest line.

  Plain caret-style versions that are semver-compatible, the same major, or the same minor for `0.x`, or the same patch for `0.0.x`, merge to the highest requirement, and their features merge to the sorted union.

  A requirement is written without its `^`.

  Any other difference, such as incompatible versions, a path against a version, two paths, or a requirement that is not a plain version such as `=1.0`, is `L0726`, which labels both entries in the files that wrote them.

  Each of the project's `dev-dependencies` is checked against those merged crates by the same rule, so a dev entry that cannot merge with them is `L0726` too, and a dev entry that can merge keeps its own line in `[dev-dependencies]`.

**`knave add <crate> [--features a,b] [--dev]` adds a crate to the project's `dependencies`, and `knave remove <crate> [--dev]` takes it out.** With `--dev`, both edit `dev-dependencies` instead. Both run inside a project and edit its file through the formatter, so comments and the rest of the file stay.

- `add` asks `cargo add` on a scratch manifest for the crate's version, so the version is Cargo's choice, and writes `(name "version" :features (...))` under the name Cargo wrote, which can turn `-` into `_` or back.

  A crate the edited section already lists keeps its features and gains the new ones.

  The crate's name must start with a letter and hold only letters, digits, `-` and `_`, and each feature must be a plain feature name that starts with a letter, a digit or `_`, or one `dep/feature` pair of such names, or the command is a usage error before it runs Cargo.

  A crate that either section lists with `:path`, under either spelling, is a usage error too, whose help names the `remove` that takes it out first.

  A crate or feature that Cargo cannot find prints Cargo's text, and a missing `cargo` is an environment error.

  The edited file replaces the old one only once it is written in full.

- `remove` deletes the crate's entry, and the section when it empties. A crate that the edited section does not list is a usage error, and when the other section lists it, the help names the `remove` for that section.

## Find the project and its files

**A command finds its project by walking up from its file, or from the working directory when it takes no file, to the nearest `project.knv`.** The project root is that file's directory. The source root is the directory of `:entry`.

- In a project, `build`, `run`, `check`, `types`, `expand` and `emit` take their file as optional and default to `:entry`.

  `check` and `build` with no file also cover the library root, the file `:lib` names, when it exists or `:lib` is written.

  A written `:lib` that names no file is an error with exit 2 under `check`, `lint` and `build`, as a written `:entry` is: the entry is still checked or built first, the error prints in the library root's turn, and the exit code is the first failure's.

  A library listed under `libraries` still loads when its `:lib` names no file.

  Outside a project, a missing file is a usage error.

- A file inside the source root resolves `use` from the source root, and its module path is its path from there, so `src/text/pad.knv` is `text/pad`. A file outside the source root resolves `use` from its own directory.
- `build` and `run` write the binary of `:entry` to `<root>/target/knave/<name>/<name>`, and `build` writes a library crate's rlib to `<root>/target/knave/<name>/lib<crate>.rlib`, where `<crate>` is the name with each `-` written `_`, from any working directory.

  `-o` names the binary, or the rlib in a project whose only program `build` builds is the library crate; beside a binary, the rlib goes to its default path.

  Any other file builds where it would outside a project.

- `build` with no file builds the library root as a Rust library crate, as `cargo build` builds `lib.rs`, when the entry is missing and unwritten, and also after the entry's binary, whether or not the entry's program loads it ([RFC 0085](../../rfcs/0085-library-build.md)).

  When the binary fails, the library crate still builds, the exit code is the first failure's, and a diagnostic that both crates report prints once.

  The crate's emission starts from every runtime definition of the project's own modules, never a listed library's, so it writes no `main` and rustc sees each private item too; a listed library's items join as they are reached. rustc builds it with `--crate-type lib`, or Cargo with a `[lib]` target, with the plan of a binary, and Cargo's rlib is copied to the rlib's path.

  A library crate's Rust has no `main`, so it calls no runtime start-up.

- `run` with no file, when the entry is missing and unwritten, is a usage error that says the project has no entry to run, and that it is a library when the library root exists or `:lib` is written, with a help that names the entry to write. It exits 2 and builds nothing.
- No module at the source root is named `project`: `(use project)` is an error.
- An error in the project file stops the command.
- `eval --root` and `repl --root` name the source root, and still walk up to find the project's libraries.
