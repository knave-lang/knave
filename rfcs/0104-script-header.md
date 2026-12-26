# RFC 0104: A single file names its own libraries in a `script` header

**Status:** Proposed
**Date:** 2026-12-26

## Problem

A Knave file outside a project cannot use a library or a crate, because only `project.knv` lists them. A tool that lives as one file in a Python or Rust repository, such as kog's `.kogworks/factory.knv`, has no `project.knv` and should not need one.

Three things go wrong today, measured with Knave 0.23.1:

- `(use kogworks deffactory)` in such a file does not resolve, so `knave check` and `knave run` fail.
- `knave fmt` finds no `header-shape` for `deffactory`, so it lays the form out as a call, with each argument aligned under the first.
- `knave run tool.knv` writes `target/knave/tool.knv/` into the working directory, which adds a `target/` folder to a repository that has nothing to do with Knave.

kog works around this: for each `kog synth` and `kog check`, it writes a hidden project under the git directory, copies the factory into it, appends a `main`, builds it and rewrites the paths in the errors.

No form of the language can solve this. A library must be found before its macros can run, so the compiler has to read the list as data.

### What the owner has settled

The project owner settled these points on 2026-12-09 and 2026-12-10:

- The file names its own dependencies, as in Cargo script ([RFC 3502](https://rust-lang.github.io/rfcs/3502-cargo-script.html)), Python ([PEP 723](https://peps.python.org/pep-0723/)) and Deno. Libraries installed on the machine are rejected.
- The form is `script`. It binds no name, as `module` binds none, so it is not `defscript`.
- It takes the sections of the project file that make sense for one file, with the same names and syntax: `:knave`, `libraries`, `dependencies` and `lints`.
- `:knave` is recommended. Without it, the running Knave is used, with a warning.
- `script` comes before the optional `(module "docstring")`.

This RFC settles the rest. The `#!` first line is item rm-8c5c.

## Options

Every option shares the header itself:

```lisp
(script
  :knave "0.25.0"
  (libraries
    (hints :path "../hints")))

(module "Prints a hint.")

(use hints hint)

(defn main ()
  (print (hint)))
```

The header emits no Rust. The program emits as it would in a project that lists `hints`. The options differ in what the header means inside a project.

### A: The header alone sets the program up

A file that a command names and that starts with `script` is a program of its own. Its header replaces the project around it: the project's libraries, crates, lints, `:knave` and source root do not apply. The same file behaves the same in every folder.

### B: The header adds to the project around it

Inside a project, the file sees the project's libraries and lints, and the header adds more. The same file then behaves differently after a move, and each key needs a rule for two values: two `:knave` versions, two levels of one lint, one library name at two sources.

### C: A header inside a project is an error

The rule is short, but the kogworks repository is a Knave project and holds `.kogworks/factory.knv`. The file would need a header in every repository except the ones that hold a project.

## Recommendation

Option A, with the rules below. Codes written `L07aa` and `L07bb` take the next free numbers of the project-file range when the build lands.

### The header

1. A file is a script when its first form is a `script` list. Comments, blank lines and a `#!` line may come before it.
2. The compiler reads the header as data and never expands it, as it reads `project.knv`. No `use` can come before the first form, so the head can only be the prelude's `script`.
3. The header takes these parts, in any order, each at most once. Each has the syntax and the checks that it has in `project.knv`.

| Part | Meaning in a script |
| --- | --- |
| `:knave "0.25.0"` | the Knave version that the script uses |
| `(libraries ...)` | the libraries that the script can `use` |
| `(dependencies ...)` | the crates that its `rust` templates can name |
| `(lints ...)` | the level and threshold of each lint |

4. A relative `:path`, of a library or a crate, and a relative local `:git` resolve from the script's directory. That is the directory of the real file, after symbolic links, so a link in `~/bin` works.
5. `(script)` with no part is valid.

### Errors in the header

Every command that reads the header reports these, and they stop the command, as an error in `project.knv` does. `knave fmt` instead warns, as it does for a project file that does not load.

| Written | Code | Title | Help |
| --- | --- | --- | --- |
| `:entry` | `L07aa` | a script takes no `:entry` | remove it: the file itself is the entry |
| `:lib` | `L07aa` | a script takes no `:lib` | remove it: no project can list a script as a library |
| `:version` | `L07aa` | a script takes no `:version` | remove it: nothing reads the version of a script |
| `:edition` | `L07aa` | a script takes no `:edition` | remove it: a script uses the compiler's edition |
| `(dev-dependencies ...)` | `L07aa` | a script takes no `dev-dependencies` | list these crates under `dependencies` |
| `(exported-tasks ...)` | `L07aa` | a script takes no `exported-tasks` | remove it: only a project has tasks |
| another key, such as `:knav` | `L0704` | unknown key `:knav` | the closest key of a script |
| another section, such as `(tasks ...)` | `L0707` | unknown section `tasks` | the closest section, or the three sections of a script |
| a name, as in `(script tool ...)`, or any other form | `L0708` | expected a key or a section | give a value after a key, as `:knave "0.25.0"` |
| a key or a section given twice | `L0709` | `libraries` is given more than once | remove one of them |
| a key with no value | `L0705` | as today | as today |
| a malformed version | `L0706` | as today | as today |

`L07aa` labels the key or the section's head with "only a project takes this". An entry inside a section gives the error that it gives in `project.knv`: `L0710` to `L0716` and `L0720` to `L0728` for libraries and crates, and `L0729` to `L0735` and `L0738` for lints. A message that says "project" about the header says "script" instead.

### `script` anywhere else

6. The compiler takes the header out only from the file that a command names. Every other `script` form reaches the prelude's `script` macro, which fails with `L0350`, as the forms of the project file do today:

```text
error[L0350]: `script` belongs only at the top of the file that a command runs
 --> helper.knv:1:1
  |
1 | (script (libraries (hints :path "../hints")))
  | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ not the header of this program
  |
  = note: a program has one header, and the compiler reads it as data
  = help: list what this file needs in the header of the script that uses it, or in `project.knv`
```

This one error covers a header below another form, a second header, a header in a module that a `use` loads, and a header in a file that a project's own program loads: its entry, library root, tests and tasks.

### The Knave version

7. `:knave` is compared as a project's is: `L0736` alone when the running Knave is older, and the warning `L0737` when it is newer.
8. A header with no `:knave` is the warning `L07bb`, "this script records no Knave version", labeled on `script`, with the help ``add `:knave "0.25.0"` ``, where the version is the running one. It changes no exit status, as `L0737` changes none.
9. `knave fmt` reports the three only for a script given as a path or through `--stdin-path`, and not for one that it reaches in a directory. It follows the same rule for projects today.
10. `knave upgrade <script>` records the running version in the header, and adds the key when it is missing. It writes no other file. A path to a file with no header is a usage error. Without this, the help of `L0737` could name no command for a script.

### Scripts and projects

11. A script inside a project ignores the project, as option A says. Commands that take no file never start from a script: `knave check` still checks the project's entry, library root and tasks.
12. `L0810`, a test outside `tests/`, does not apply to a script, because its tests can only be in its own file or in the modules beside it.

### A script and another local module

13. `(use text/pad pad-left)` in a script loads `text/pad.knv` from the script's directory, as a file outside a project does today. Inside a project it does not search the source root.
14. That module belongs to the script's program. It can `use` the libraries of the header and name its crates, and the header's lint levels apply to it.
15. The module has no header of its own (rule 6). A command that names the module directly, such as `knave check text/pad.knv`, does not know the script, so it does not find the script's libraries. `knave check` reports `L0204` and `knave fmt` warns `L0263`, as today. A program of several files that need libraries on their own belongs in a project.
16. A library's name takes precedence over a local module of the same name, with the warning `L0251`, as in a project.

### How each command finds libraries and crates

| Command | With a script |
| --- | --- |
| `check`, `types`, `expand`, `emit`, `doc --file` | read the header, walk the libraries, then work as in a project that lists them |
| `run`, `build` | the same, and build through Cargo when the header or a library lists a crate. Arguments after `--` reach the program |
| `test <script>` | runs the tests and docstring examples of the script and its local modules, with the header's libraries and crates |
| `test <directory>` | composes one program from the files, so a script among them is `L0350`. Name the script instead |
| `lint <script>` | checks the program, runs the rules, and applies the header's levels. A rule that needs a whole project, such as `folder-modules`, reports nothing |
| `lint` in a project | lints each script that it walks as a program of its own, with the header's levels. The project's levels do not apply to it |
| `fmt` | finds the `header-shape` of each imported macro in the header's libraries and beside the script. It reads the header of each script it reaches, in a directory too, and lays the header out by `prelude/project-file` |
| `eval <script>` | the header's libraries. Crates stay the error `L0719`, as in a project |
| `doc --write` | writes no page for a script, because no module can `use` one |
| `repl`, `task`, `new`, `add`, `remove` | take no file, so they read no header |

When `fmt` cannot read the header or find a library, it prints one warning, formats with the shapes it has, and exits as if the header had loaded, as for a project.

**The language server.** Knave has none today. Editors call `knave fmt - --stdin-path <file>` and `knave eval --stdin --json <file>`. Both take the header from the text on standard input and not from the file on disk, so an unsaved change to the header counts, and take the directory from the path. A later language server MUST find a script's libraries through the same type as the commands, from the text of the open buffer, and fetch a commit only when the store lacks it.

### Where builds and checkouts go

17. A `:git` library uses the store that projects use, `$XDG_CACHE_HOME/knave/git/<commit>`, or `~/.cache/knave/git/<commit>` without the variable.
18. A script builds in `$XDG_CACHE_HOME/knave/scripts/<hash>/`, or `~/.cache/knave/scripts/<hash>/` without the variable, where the hash is of the script's real path. The directory holds the generated crate, the binary, the test runner and `Cargo.lock`. Nothing is written beside the script or in the working directory. A script inside a project builds there too. With no cache directory at all, `build`, `run` and `test` are an environment error, as the git store is.
19. Crates build in the target directory that projects share, `$XDG_CACHE_HOME/knave/target` by default, under its 10 GB limit.
20. The build directory records the script's path. Each build of a script removes the directories whose script is gone, unless a build holds one. The shared target then drops their output by its rule for a deleted build directory.
21. `knave build <script> -o <path>` writes the binary to `<path>`. Without `-o` it stays in the build directory.
22. `Cargo.lock` stays in the build directory, so two machines can pick different compatible versions of a crate. Cargo script does the same. A header can write `"=1.0.228"` to pin a crate that it lists.

This is a cache of the user's builds, like the shared target, and not of the compiler's own work, so it follows the rule in `AGENTS.md`.

A file with no header keeps today's behavior in every command.

### How it fits the compiler

- `prelude/project-file` defines `script` beside `defproject`, with `(header-shape (script) :one-per-line)` and `(project-role script script-head)`, and the prelude re-exports it. The compiler takes the name from the role, as it takes `defproject`. A program that defines its own `script` shadows it, as with every prelude name.
- `ProjectReader` and the reader of the header share the section readers. The part that both produce, the version, libraries, crates and lints, becomes one type that `LibraryWalk`, `LintLevels` and `CompilerCheck` take in place of `Project`.
- `LocatedProgram::of_file` is the one place that chooses between the header, the project around the file and neither. `fmt` and `lint` ask the same type for each file.
- The header needs no kernel form.

## Prototype

No compiler change was built. These runs used Knave 0.23.1 and a project beside the file in place of the header, because the header has the meaning of such a project.

- **Today:** `knave check` on a file with a `script` header reports `L0201`, cannot find `script`. `knave fmt` lays the header out as a call.
- **Header layout:** `knave fmt` on a `defproject` with the same sections gives the layout shown below, from the same `:one-per-line` marker.
- **Factory layout:** `knave fmt` on this repository's `.kogworks/factory.knv`, with kogworks listed, moved the settings from under `knave` to two columns, as shown below.
- **Running the factory:** in a copy of kogworks, `deffactory` also defined `main`. `knave run factory.knv` on the unchanged factory of kogworks printed its committed `factory.json`, byte for byte. The first run took 1.9 seconds and the second 0.1 seconds.
- **`eval` is no replacement:** `knave eval factory.knv '(print (factory-json))'` is `L0719`, because kogworks uses crates.
- **Links:** `knave check` on a symbolic link to a file that uses a module beside the real file reports `L0204`, which is why rule 4 follows links.

## kog's factory as a script

`.kogworks/factory.knv` of this repository, as `knave fmt` lays it out:

```lisp
(script
  :knave "0.25.0"
  (libraries
    (kogworks :git "https://github.com/KarlHarnois/kogworks"
              :rev "8bbd3016e8f05a9916d1dcbb5ced22a5f7ddf1cf")))

(use kogworks deffactory)

(deffactory knave
  :roadmap "knave"
  :max-active 20
  :merge gh-direct
  :runner ringleader
  (roles (manager :agent "claude-personal"
                  :session "knave-manager-2")
         (worker :agent "claude-personal")
         (reviewer :agent "claude-personal")
         (design-reviewer :agent "claude-personal")))
```

The kogworks repository writes `(kogworks :path "..")` instead, so its factory uses the code beside it. Rule 11 makes this work inside the kogworks project.

What kog changes:

- **`deffactory` also defines `main`**, which prints `(factory-json)`. A factory file then runs as it is, and kog appends no text to it.
- **`kog synth` runs `knave run .kogworks/factory.knv`** and takes the JSON from standard output.
- **`kog check` runs `knave check`, `knave lint` and `knave fmt --check` on `.kogworks/factory.knv` itself.** The errors name the real file, so kog replaces no path in them.
- **`kog init` writes the header**, with the version that `knave --version` prints and the rev that kog was built from.
- **kog deletes `src/factory-workspace/`**, the scratch build and the text search for `(use kogworks deffactory)`. A missing header or `use` is Knave's own error.

One behavior changes. Today kog builds the factory with the kogworks rev that kog itself was built from. Afterward the file's `:rev` decides, so a newer kog can read JSON from an older `deffactory`. The JSON already holds a `schema` number, and kog MUST refuse one that it does not know, with a help to update `:rev`.

## Build items

Under epic rm-d4e6, in this order. Each updates the rule files of `docs/language/` that it changes, and adds its fixtures and CLI tests.

1. **The compiler reads a `script` header, and `check` resolves its libraries.** The prelude's `script`, its role and shape, the shared section readers, the errors of the header, `L0350` elsewhere, the version checks and `L07bb`, `LocatedProgram`, and the commands `check`, `types`, `expand`, `emit`, `doc --file` and `eval`. Rules 1 to 8, 11 and 13 to 17.
2. **`knave fmt` finds a script's header shapes.** The header's own layout, libraries for each file, `--stdin-path`, and the warnings. Rule 9. After 1, and after the split of `src/cli/fmt.rs` that rm-31ed designs if that lands first.
3. **`run`, `build` and `test` build a script in the user's cache.** The build directory, Cargo, `Cargo.lock` and the removal of old directories. Rules 18 to 22, and the script in the `writing-knave` skill. After 1.
4. **`knave lint` lints a script by its own header.** One set of levels per program in place of one per run, rule 12, and `doc --write`, which skips scripts. After 1.
5. **`knave upgrade <script>` records the version.** Rule 10. After 1.

On the kogworks roadmap, after 1 to 4 are released:

6. **`deffactory` defines `main`, and `kog init` writes a header.**
7. **kog runs the factory as a script and deletes `src/factory-workspace/`.** The factories of kogworks, knave and rmap gain their headers in the same step, because a factory without one stops working.

rm-8c5c, already filed, lets the file start with `#!`. The epic's criterion on `./script.knv` needs it and item 3.

## Decision

Not decided yet. The project owner decides these questions:

1. Does a script inside a project ignore the project (option A)?
2. Is a header in a file that another file loads an error (rule 6), or is it ignored?
3. Does `knave upgrade` take a script's path (rule 10)? RFC 0079 gave the command no argument.
4. Does `Cargo.lock` stay in the cache (rule 22), or go beside the script?
5. Does the factory's own `:rev` choose the kogworks code, in place of the rev that kog was built from?

This RFC recommends option A, the error, the path, the cache and the file's `:rev`.

## Rejected options and why

- **B, the header adds to the project:** the meaning of a file would depend on its folder, and each key would need a rule for two values.
- **C, an error inside a project:** the kogworks repository could not hold its own factory as other repositories do.
- **Ignore the header of a loaded module:** its libraries would be missing with no word about the reason.
- **Merge the headers of loaded modules:** a program would have several versions, lint tables and library lists, and a command would have to read every module before it could find a library.
- **Build in `target/` of the working directory, as a file with no header does:** the folder would appear in repositories that do not ignore it, and one script run from two directories would build twice.
- **`Cargo.lock` beside the script:** it makes the versions repeatable, but it turns one file into two. It can follow later as an option.
- **`dev-dependencies` in a script:** the tests of a script are in the script, so one list serves both.
- **The header in a comment, as in PEP 723:** the reader would give a comment a meaning, which needs an exception to a rule of the syntax.

## Rule

[docs/language/project-file.md](../docs/language/project-file.md). The build adds the rules of the header there, and the rules of each command to that command's file. Nothing changes until then.
