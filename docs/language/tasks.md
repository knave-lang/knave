# Tasks

## Define and run a task

**A task is a command of the project, written in Knave under `tasks/`** ([RFC 0066](../../rfcs/0066-project-tasks.md)).

`deftask` defines one, with the shape of `defn`.

The prelude exports it, so a task file needs no `use` for it.

It is a small macro of `prelude/syntax` that hands the call to `define-task`, a macro of `prelude/task`, through `(require-module (quote prelude/task))`, so a program loads `prelude/task` only when it writes a task.

Any `.knv` file under `tasks/` holds any number of tasks, and the project file lists none.

```lisp
(use preview serve-preview)

(deftask serve (:port u16 8000 :open false)
  "Serves the site and rebuilds it on change."
  (serve-preview port open))
```

- `knave task` lists each task in name order: its name, its positional parameters as `<name>`, its flags as `[--port 8000]`, `--port <port>` for a required flag, or `[--open]` for a switch, and the first line of its docstring, which sits where `defn` takes one.
- `knave task <name> [arguments]` builds a program whose entry calls that task with the arguments after the name, and runs it at the project root, wherever the command was typed.

  The command exits with the task's exit code.

  A task's value is the program's result, as `main`'s is, so a task that returns an `err` fails as `main` does.

  A task's value is `unit` or a `result` whose error implements `display`: any other value is `L0404` on the task's name, because the runner passes it through `task-outcome`, a trait of `prelude/task` that only those implement.

- The parameter list is flat, as `defn`'s keyword parameters are.

  The positional parameters come first, each a name or a name and a type, as `(who string)`, and take the positional arguments in order.

  Each keyword then takes a `--name` flag, followed by an optional type and an optional literal default, a number, a string or a bool, as `(who :port u16 8000 :open false)` or `(:port 8000)`.

  A flag with no default is required.

  A flag whose default is `false` is a switch: `--open` sets it to `true`.

  A default is a literal, never an expression, unlike a `defn` default, because it stands for text on a command line.

  A string default is a `string`.

  A name after a flag's type and default is an error, because the positional parameters come first.

- Every word after the task's name belongs to the task, so `knave task serve --color teal` gives `--color` to the task. `knave`'s own flags, such as `--release`, go before the name.
- A flag takes its value as the next word or after `=`, as `--port 9000` or `--port=9000`.

  A switch takes no value, so `--open=true` is an error.

  A lone `--` ends the flags, so every later word is positional.

  A flag given twice is an error, and so is a value after a switch, `--open true`, and a flag followed by another flag, `--port --open`, which says that `--port` needs a value.

  `--help` prints the task's usage line and its docstring, keeping its indentation relative to the text, and exits 0, so a task cannot name a flag `:help`, `L0360`.

- Each argument parses into its parameter's type with `parse`, so a parameter's type must implement `from-str`, and a default takes its type by the usual literal pinning. A parameter whose type has no `from-str` is `L0404` on that parameter in the `deftask`.
- A parameter keeps the type that inference gives it, so in `(deftask pinned (port) (println (double port)))` `port` is the `u16` that `double` takes.

  A parameter that nothing fixes, as `who` in `(deftask greet (who) (println who))`, takes a `string`, because a command line gives text.

  `knave task` finds which: `(task-signature name)`, a macro of `prelude/task`, expands to `(infer task-function)`, the command checks a program that holds it and reads the signature text from the typed program, then passes the text to the runner, `(run-task name signature)`.

  `run-task` gives `string` to each parameter whose type in the signature is a type variable of its `where`, or a `ref` or `mut` of one, and has no written type, literal default or switch, and leaves every other parameter alone.

  The rule lives only in `prelude/task`.

  `run-task` places each argument at its parameter in the `deftask` with `pinned-at`, and the call at the task's name, so when the body needs more of such a parameter than a `string` gives, as `number` in `(deftask area (side) (println (square side)))`, the checker's `L0404` labels `side`, and a trait the program implements for `string` works as for any other `string`.

  No error of a task labels the generated runner or lookup source.

  `run-task` also reads the task's result type from the signature.

  A `result` whose success type is open and unbounded, as in `(err "boom")`, takes `unit` there, through `unit-success`, as `main`'s does.

  A `result` whose error type holds an open type, as in `(ok (do))` or `(err (vec))`, or whose success type is open and bounded or holds an open type inside it, as in `(ok (vec))`, is `L0362` at the task's name under `knave task` and `knave check` alike.

  A parameter's type variable that `run-task` gives `string` is not open there, so `(err who)` fails with the argument as its message.

- A missing or extra positional argument, an unknown flag, a flag with no value, a value given to a switch, a flag given twice, a required flag that is absent, and an argument that does not parse each print an error that names the task or the parameter, and exit 2. Each but the last also prints the task's usage line.
- `use` in a file under `tasks/` searches `tasks/` first, then the source root, and reaches the project's libraries, under every command.

  A task never reaches a module under `tests/`, through `tasks/` or the source root, and the source root never reaches back into `tasks/`.

  The check compares canonical paths, so `:entry "./main.knv"` or a symbolic link does not reach `tests/` either.

  The source root also never reaches into `tasks/`, so a task uses another task module by its path from `tasks/`, with or without a `tests/` directory.

  Such a `use` is `L0204`, with a note that names the file and a help that says how a task reaches a module.

  A directory that a symbolic link leads out of `tasks/` is not part of the task tree, and a file under `tasks/` whose path holds a space, a parenthesis, a quote or a semicolon is a usage error that names it.

- A `deftask` in a module outside `tasks/` is `L0359`, labeled on its name, under every command: `define-task` asks whether `(project-folders form)` holds `tasks`.

  The task tree leaves out every hidden folder under `tasks/`, as `tasks/.shared/`, and every file named `project.knv`, so a `deftask` in a module there that a task file uses is `L0359` too, under `knave task` and `knave check`, which read the tree, and so is one in a library whose folder lies under `tasks/` when a task file loads it through the library.

  So is a module that a task file uses by a path other than its path from `tasks/`, through a hidden symbolic link, as `(use .alias/more)`, when the task file loads it before the tree does; when the tree loads it first, the task file's path uses the tree's module, since each file loads as one module.

  The error says which reason applies.

  A task whose only form is a string is `L0361`, because that string is its body.

- A file under `tasks/` whose module path is `prelude`, `kernel`, `code` or under `prelude/` is `L0257`, with a help to rename it, because those paths are the compiler's and the file's tasks would never run. One whose module path starts with the name of a library the project lists is `L0258`, because the library loads in its place.
- A task's name is kebab-case, `L0357`: words of lowercase letters and digits, joined by single dashes, starting with a letter, as `build-2024`. Two tasks of one name are `L0356` at the second `deftask`, with the first marked. A positional parameter after a flag is `L0358`.
- Outside a project, in a project with no `tasks/` directory, no `exported-tasks` section and no direct library that exports a task, and for an unknown name, `knave task` is a usage error with a help. An unknown name suggests the closest task.
- `knave check` with no file, or with a file under `tasks/`, checks that file or `:entry`. Then, with no file, it checks the library root as its own program unless the entry's program loads it.

  Then it checks the task tree twice whatever the number of tasks: once to read every task's signature, and once as one program whose entry runs every task's runner with its signature, so it accepts and rejects what `knave task` does.

  `knave task <name>` checks twice too: once for the signature and once to build.

  An error that two checks report prints once.

  `knave fmt` with no path covers `tasks/`.

  `build` reads no task: it tests only whether `tasks/` or the `exported-tasks` section exists.

  `test` does not read `tasks/`.

- `knave check` and `knave lint` with no file skip a missing `:entry` that the project file does not write when the project has a library root, a `tasks/` directory or an `exported-tasks` section, and check the library root and the task tree alone, so a library or a project of tasks needs no entry ([RFC 0083](../../rfcs/0083-library-root-in-check-and-lint.md)).

  A written `:entry` that names no file stays an error, even beside a library root, under `check`, `lint`, `build` and `run`.

  With the entry missing and unwritten and no library root, `build` with no file prints `nothing to build: the project has no entry and no library root` and exits 0 when the project has a `tasks/` directory or an `exported-tasks` section, and otherwise fails with one error that names the missing entry, the missing library root and the missing tasks, with exit 2.

- A task builds as `run` builds a file, through rustc or, in a project that uses crates, through Cargo, into `<root>/target/knave/<name>/tasks/<task>/`. Its Cargo bin is named `<name>-task-<task>` and its build directory's hash. A task that the command does not run emits no Rust.

**A project runs the tasks that its direct libraries export** ([RFC 0081](../../rfcs/0081-library-tasks.md)). `crates/knave/src/cli/` resolves `knave task <name>` and words its errors, because the rule picks which program to build.

- The project's own task of that name runs first. Otherwise the one direct library whose `exported-tasks` section lists the name runs its task, and two or more such libraries are a usage error that names each with its qualified form. A library's library exports nothing to the project.
- `knave task <library>/<task>` runs that library's export, shadowed or shared.

  A name with a `/` that does not split into two nonempty names, a library the project does not list, a library that exports no task and a task the library does not export are usage errors.

  For a `:git` library that exports no task, the error names its pinned revision, and its help says to pin another `:rev`.

  In a project with nothing to list, a name that is a listed library, bare or before a `/`, gets that library's error in place of the missing `tasks/` one.

  An unknown name suggests the closest task, the project's own or a library's, as the qualified form when the bare name runs another task.

  Every such error exits 2.

- A library task runs at the root of the project where the command was typed, and takes its arguments as a project task does.

  It builds and checks as `knave task` in the library's own folder would: from the library's task tree, its source root, its module paths, its libraries and its crates, with its `Cargo.lock` copied to `<root>/target/knave/<name>/library_tasks/<library>/Cargo.lock` and never written back.

  It builds into `<root>/target/knave/<name>/library_tasks/<library>/<task>/`, with a Cargo bin named `<name>-library-task-<library>-<task>` and its build directory's hash.

- `knave task` with no name lists the project's own tasks, then one block per direct library that exports a task, in library name order: the library's name, then one line per exported task, indented by two spaces and aligned within the block, in the layout `prelude/task` gives, `(task-listing :library "lint" :exported "check" :qualified "check")`.

  Each line shows the name that runs its task, the qualified form when the project's own task shadows the name or another library exports it too.

  With no task of its own, the listing starts with the first block.

  When the project's own task program fails, no block prints.

  When a library's program fails, its errors print, its block is left out, the rest prints, and the command exits 1.

- `knave check` and `knave lint` with no file also check the task program of each direct library that exports a task, so they reject what `knave task` rejects. `knave lint` never lints a library's task.
- A library task applies no project's `lints` levels, prints no warning and compares no `:knave`, because the dependent cannot edit the library's files. Its errors print, and an `L0367` of the library stops the run, with a note that names the library and, for a `:git` library, a help to pin another `:rev` in place of an edit.
