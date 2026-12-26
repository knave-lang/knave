# Project file

## The file and its keys

A project is a directory with a `project.knv` file ([RFC 0061](../../rfcs/0061-project-file.md)). The file holds one `defproject` form, which the compiler reads as data and never expands.

```lisp
(defproject browser
  :knave "0.18.0"
  :version "0.1.0"
  :entry "src/main.knv"
  :edition 2026

  (libraries
    (hints :path "../hints")
    (keymap
      :git "https://github.com/KarlHarnois/keymap"
      :rev "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"))

  (dependencies
    (cef "144.0")
    (serde "1.0" :features ("derive")))

  (dev-dependencies
    (proptest "1.5"))

  (lints
    (unused-binding allow)
    (unreachable-arm deny)))
```

- The name follows `defproject` and is the only required part. It is kebab-case: words of lowercase letters and digits, joined by single dashes, starting with a letter.
- `:entry` defaults to `src/main.knv`, `:lib` to `src/lib.knv`, `:version` to `"0.1.0"`, and `:edition` to the compiler's edition, 2026. An edition other than 2026 is an error.
- `:knave` records the Knave version the project uses, as a release version string such as `"0.18.0"` ([RFC 0079](../../rfcs/0079-project-knave-version.md)). Any other string is `L0706`. It has no default, and a project without it gets no version check.
- Every command that finds the project compares the running compiler with the root project's `:knave`; a library's is never compared.

  A compiler older than `:knave` is the error `L0736`, with a help that names `cargo install knave --version <version> --locked`.

  That compiler reports `L0736` alone, in place of every other problem that loading the project finds, a library's problems included, since a newer Knave may accept the rest.

  `knave fmt` compares the project around each starting point, the working directory with no path and each given path otherwise, and never a project root that it reaches below one.

  A newer compiler is the warning `L0737`, with a help that names `knave upgrade`.

  No lint level changes either, and only `knave upgrade`, which records the running version, clears the warning.

- A dependency is a list: the name, an optional version string, then `:key value` pairs. A feature is a string.
- A crate dependency takes a version or a `:path`, and MAY take `:features`.
- A library takes `:path`, or `:git` with `:rev`, and no version. `:rev` is a full 40-digit commit hash.
- An unknown key or section is an error that suggests the closest name. A key, a section or a dependency given twice is an error.
- The `lints` section sets the level of each lint, an `L08xx` code, by its name: `allow`, `warn` or `deny` (see [Lints](lints.md)).

  An entry MAY also hold a threshold, the limit of a lint that takes one, before or after the level, as in `(folder-modules warn 20)`.

  With no level written beside it, the threshold keeps the lint's default level, and with no threshold written, the lint keeps its default threshold.

  A mistake in the section is one of these errors, which every command that reads the project reports:

  - An unknown lint, `L0729`, suggests the closest lint's name, or the lint's name when the entry gives its code.
  - An unknown level is `L0730`.
  - A lint listed twice is `L0731`.
  - An entry with no level is `L0732`.
  - A malformed threshold is `L0733`: a threshold is a whole number from 0 to 4294967295.
  - A threshold that no rule reads is `L0738`: the lint takes none, or its level is `allow`, by the entry or by default.
  - Two levels or two thresholds in one entry are `L0709`.
  - A level written as a string or a list is `L0734`.
  - A name written as a string, a number or a list is `L0735`.

  Only the root project's section applies: a library's section is read and checked, but sets no level.

- The compiler reads and checks `dependencies` and `dev-dependencies`.

  Only the program that `knave test` builds can use a project's `dev-dependencies`, and a library's `dev-dependencies` never join a dependent's manifest.

  Until the rest of RFC 0061 lands, `eval` and `repl` in a project that uses crates are an error, `L0719`, labeled on the project's first crate, or on the library entry that adds crates.

  An empty section is allowed.

- The `exported-tasks` section names the tasks that every project listing this one under `libraries` can run ([RFC 0081](../../rfcs/0081-library-tasks.md)), as bare names, `(exported-tasks lint)`.

  A task the section leaves out runs only in its own project, and a project with no section exports nothing.

  An entry that is not a bare name is `L0708`, and a name listed twice is `L0709`.

  Each name that no `deftask` of the project's `tasks/` defines is its own `L0367`, labeled on the name, with a help that suggests the closest task.

  `prelude/task` reports it in one lookup per name, `(exported-task-check :exported-task name)`, which the command runs after it collects the names of the tasks, so `knave task`, `knave check` and `knave lint` report it beside the task tree's other errors.

  A section counts even when it names no task, and a project with the section and no `tasks/` folder, or a `tasks` file, still collects its tasks, from no task file, and reports each name.

## Layout

**`knave fmt` lays out the project file by the shapes in `prelude/project-file`.**

The module states `(header-shape (defproject name) :one-per-line)` and the same marker for each section, so when a form breaks, each key and each dependency takes a line of its own.

`knave new` writes its files through the formatter.

A program that uses `prelude/project-file` and calls `defproject` or a section gets `L0350`, because the form belongs only in the project file.

The module declares each form's role with `project-role`, such as `(project-role libraries library-section)`, and the compiler takes the project file's names from those roles.
