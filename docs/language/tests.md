# Tests

## Write and run tests

**`deftest` defines a test, and `assert` checks a value inside it** ([RFC 0055](../../rfcs/0055-tests.md), [RFC 0056](../../rfcs/0056-test-amendments.md), [RFC 0068](../../rfcs/0068-tests-without-use.md)).

The prelude exports both, and `run-tests`, so a test module needs no `use` for them.

Each is a small macro of `prelude/syntax` that hands the call, as written, to a macro of `prelude/test` through `(require-module (quote prelude/test))`, so a program loads `prelude/test` only when it writes one of them.

`prelude/test` exports the same three macros, so `(use prelude/test assert deftest)` still works.

```lisp
(deftest pads-left
  (assert (= (pad-left "7" 3) "  7")))

(deftest trims-right
  "Removes trailing spaces, not inner ones."
  (assert (= (trim-right "a b  ") "a b ")))
```

- A test's name is a symbol that is not a keyword. A string before at least one more body form is the docstring, as for `defn`, and a failure prints its first line.
- A test's function ends with a unit form, so a test's value is dropped and a test passes when it returns. A test that returns an `err` passes: `assert` is what fails a test. An open type in a test's last form is `L0407` at the innermost open value of that form under every command.
- A test sits at the top level of a module.

  In a project, a test belongs in a file under `tests/`, at any depth, and tests a module through the functions it exports: a `deftest` written in any other file of the project, `tasks/` included, is the lint `L0810`, labeled on the test's name.

  Its help moves the test into `tests/` and tests the module through the functions it exports, since a test under `tests/` reaches no private name; in `tasks/` it moves the code the test tests into a module under the source root and tests that module from `tests/`, since a test under `tests/` reaches no task module.

  `define-test` warns when `(project-folders form)` holds `source`, so a file is under `tests/` when the project loads it through `tests/`, also through a symbolic link, one into `tasks/` included.

  The test still expands and checks where it is, and it still runs, whatever the lint's level.

  The lint does not apply outside a project or in a library that a project uses, such as one in a folder of the project that holds its own project file, under `tasks/` too, and no `deftest` in a docstring example is `L0810`.

  A `deftest` in a body is `L0208`.

- `deftest` defines the test's function under an introduced name, `test-` and the written name, so no name of the program collides with it, `knave check` and `knave types` leave it out, and its Rust name yields to an item the program wrote. A test name is not a binding, so `(doc pads-left)` finds only a binding the program wrote.
- Every command expands and type checks every test. A test emits Rust only under `knave test`, because the emitter writes only what `main` reaches.
- A second test of one name in one module is `L0333`, at the second test, with the first marked.
- A test's full name is its module's path, `/`, and its name, such as `text/format/pads-left`.

`assert` takes one form and an optional message.

A failed `assert` ends its test.

The message runs only when the check fails, as with Rust's `assert!`, so a message that panics does not fail a passing `assert`.

A string literal is the closure's value, and any other message is `(str message)` in the closure, so a variable keeps its value.

When the form is a call of the prelude's `=` with two arguments, `assert` passes each side to the check, in order, with the comparison as a closure, `(fn (left right) (= left right))`.

So each side runs once, a side keeps its value, the comparison type checks as a written `=` does, with a literal or `none` taking its type from the other side, and a side without `show` is reported at that side.

A mismatch between the two sides labels the whole `assert`, because the closure's names take its location.

A failure shows both sides in their printed form.

A side that is a `deref` is borrowed at the check as at any template's `(ref T)` parameter, so `(assert (= (deref counted) 2))` passes `counted` itself.

`assert` accepts what `=` accepts and rejects what `=` rejects.

Any other form shows as written.

`assert` works in any code, as Rust's `assert!` does, so a helper that a test and `main` share builds, and `assert` works under `build`, `run`, `eval` and the prompt. A failed `assert` panics, and with no runner the panic prints its location, its written form, both sides of `=` and its message:

```text
assertion failed at text/format.knv:12:3: (assert (= (pad-left "7" 3) "007"))
left:  "  7"
right: "007"
```

| The `assert` | Calls | Type |
| --- | --- | --- |
| any form other than `=` | `check-true` | `(fn ((ref str) (ref str) bool) unit)` |
| any form other than `=`, with a message | `check-true-with` | `(where ((m display)) (fn ((ref str) (ref str) bool (fn-once () m)) unit))` |
| `(= left right)` | `check-equal` | `(where ((a show) (b show)) (fn ((ref str) (ref str) (ref a) (ref b) (fn ((ref a) (ref b)) bool)) unit))` |
| `(= left right)`, with a message | `check-equal-with` | `(where ((a show) (b show) (m display)) (fn ((ref str) (ref str) (ref a) (ref b) (fn ((ref a) (ref b)) bool) (fn-once () m)) unit))` |

Each check takes the `assert`'s location, from `form-location`, and its written text first. A failed check stores its record in a static of the runtime, where the runner finds it, then panics.

`(run-tests)` and `(run-tests :marker "<marker>")` expand to the program's test runner: one call per test and docstring example of every module that `(project-modules)` returns, in load order and then source order, between a start and a finish.

A library's tests expand and check but do not run.

A program that calls `run-tests` from its own `main` checks only the docstring examples of its project's modules.

`(check-library-examples)`, written at the top level of a module, checks the docstring examples of every library the program loads: it binds each one to a `def` with an introduced name that nothing calls, so they emit nothing.

Without `:marker`, the runner reads its marker from the environment variable `KNAVE_TEST_MARKER` when it starts and then removes the variable, so a process that a test starts does not see it.

An unset variable gives an empty marker.

`:untested <module>`, at the end of either form, adds the list of names that `<module>` exports and no test writes.

The checks and the runner are `rust` templates over runtime parts in `prelude/runtime/`, one per marker, so the emitted Rust holds a function only when it calls that function.

The runner runs each test under `std::panic::catch_unwind` and writes the records that `knave test` reads.

**`knave test [path] [--filter <text>]` builds one program that runs the tests, and runs it.**

- With no path in a project, from any directory in it, the path is the `tests` directory at the project root. A project without one runs no tests, as an empty `tests` directory does, and exits 0. Outside a project, no path is a usage error. A given path is used as given.
- A file is an entry: its module and every module it reaches through `use` run their tests.

  A directory makes every `.knv` file under it an entry, except `project.knv` and a file in a hidden directory or the build directory: `target` at the project root, or at the walked directory outside a project, with the directory as the root of `use`.

  As under `tasks/`, the walk skips a directory that a symbolic link leads out of the walked directory.

  In a project, an entry reaches the project's libraries, and `use` searches the entry's root first and then the source root, so `tests/parse.knv` can `(use parser)` and a module in `tests/` hides a source module of the same path.

  The hiding is the warning `L0256`, once per hidden module, at the first `use` written in a file that loads it.

  A module's path is its path from the source root when its file is inside the source root, and from the directory otherwise, so `knave test .` loads each source module once.

  A file under the directory whose module path is `prelude`, `kernel`, `code` or under `prelude/` is `L0257`, with a help to rename it, because those paths are the compiler's and no test in the file would run.

  One whose module path starts with the name of a library the project lists is `L0258`, because the library loads in its place, so `knave test src` refuses a `src/hints.knv` that a library `hints` hides.

  A single file given to `knave test` whose module path is the compiler's is `L0257` too.

  A file under the directory whose path holds a space, a parenthesis, a quote or a semicolon is a usage error that names it, as under `tasks/`, because it cannot be a module.

- The program's `main` is `(run-tests)`, resolved in the scope of `prelude/test`, which `knave test` loads, and expanded after every module. Before it, `knave test` loads a generated module, `prelude/library-examples`, that writes `(check-library-examples)`. An entry's own `main` is checked and does not run, and a test that calls it calls `main_2` in Rust.
- In a project with crates or `dev-dependencies`, `knave test` builds through Cargo.

  It writes the crate into `test_runner` under the project's build directory, with both dependency sections and a `[[test]]` target with `harness = false` named after the project, `tests` and the hash of its directory's path, and runs `cargo rustc --test <target>`, as `build` runs `--bin`.

  Cargo's binary is copied into a temporary directory of the run, and the run starts that copy.

  Any other test program builds with rustc in a temporary directory.

- `--filter <text>` runs the tests whose full name contains the text, and `--exact <name>` runs the test of that full name.

  A second positional argument is a usage error whose help points to `--filter`.

  `knave test` passes either to the program as its arguments, and the runner applies it.

  When no test is selected, a filter adds ``note: no test name contains `<filter>` `` and `--exact` adds ``note: no test is named `<name>` `` on standard error.

- `knave test` passes a new random marker to each run in `KNAVE_TEST_MARKER`, so the program's source is the same from run to run and an unchanged Cargo build stays fresh.
- `--untested <module>` adds `:untested <module>` to the call. A module that the program does not load is a usage error before the build, ``error: the program does not load module `<module>` ``.
- Tests run one at a time, in the order `run-tests` calls them, and read the standard input of `knave test`. The program's standard error passes through.

**The runner writes a record for each event: the marker, a printed form in the printed form of [RFC 0048](../../rfcs/0048-printing-values.md), and a newline.** `knave test` finds a record anywhere in the program's standard output, as `eval` finds its marker, strips it, and passes the rest of the output through where the program wrote it.

| Record | Written |
| --- | --- |
| `(untested "<module>" <count of exports> "<name> <name> ...")` | first, only with `:untested` |
| `(start <count of selected tests>)` | before the first test |
| `(test "<full name>" "<docstring's first line>")` | before each selected test, followed by a flush |
| `(ok)` | after a test that returns |
| `(fail "<location>" "<written assert>")`, with an optional `"<message>"` | after a failed `assert` on a form other than `=` |
| `(fail-equal "<location>" "<written assert>" "<left>" "<right>")`, with an optional `"<message>"` | after a failed `assert` on `=`, with each side's printed form |
| `(panic "<location of the deftest>" "<message>")` | after any other panic |
| `(done)` | after the last test |

**`knave test` prints every line of the report from the records:**

```text
untested in text/format (1 of 3): trim-right
running 2 tests
test text/format/pads-left ... ok
test text/format/trims-right ... FAIL
FAIL text/format/trims-right: Removes trailing spaces, not inner ones. (text/format.knv:20:3)
    (assert (= (trim-right "a b  ") "a b "))
    left:  "a b"
    right: "a b "
1 passed, 1 failed
```

- A test's own output follows `test <name> ... ` on the same line, and the result starts the next line. `knave test` adds a newline before the result when that output does not end with one.
- A failure prints the test's full name, the first line of its docstring after a colon, and the location of the failed `assert`, or of the `deftest` for any other panic. The written `assert`, both sides of `=`, the message and a panic's message follow, each indented 4 columns.
- The untested line prints no names when every export is written: `untested in text/format (0 of 3)`.

**A test that ends the process, through `exit`, an abort or a stack overflow, crashes the run.** Its record of `(test ...)` has no result after it and the program writes no `(done)`. `knave test` then prints `CRASH` as the test's result, the reason, the number of tests not run when it is not 0, and a count line that names `crashed` and `not run`:

```text
running 3 tests
test crash/first-one ... ok
test crash/crashes ... CRASH
CRASH crash/crashes: the program exited with code 3
1 test not run
1 passed, 0 failed, 1 crashed, 1 not run
```

| The test | The reason |
| --- | --- |
| calls `(exit N)` | `the program exited with code N`, even for `(exit 0)` |
| aborts, or overflows its stack | `the program stopped on signal 6 (SIGABRT)`, after Rust's own lines on standard error for a stack overflow |
| is stopped by signal N | `the program stopped on signal N (<name>)`, with the name when it is the same on Linux and macOS |
| Exit code | When |
| --- | --- |
| 0 | every selected test passes, or no test is selected |
| 1 | a test fails or crashes, whatever the program's own exit code or signal, or the program has errors |
| 2 | a usage error |

**A docstring example is a test.** An example is a form, such as a call, a bare name or a literal, that starts a line of a docstring paragraph and ends it, with its result on the next line after `=> `:

```lisp
(defn twice (x)
  "Doubles a number.

  (twice 3)
  => 6"
  (* 2 x))
```

- `knave test` runs every example of every module of the project, and checks without running the examples of every library. The prelude's examples are neither run nor checked. Only `knave test` reads examples: `knave check` and `knave build` do not.
- A docstring's examples form one test, whose full name is its module's path, `/doc:` and the term, such as `text/format/doc:twice`, so `knave test path --filter doc:` runs only doc tests. They run in order and share their `local`s.
- An example compares with `=`, as `(assert (= (twice 3) 6))` does. The result is one form, read as code. A failure reports the location of the example, and `left` and `right` as `assert` does.
- A result whose last line ends in `...`, as in `=> into-sorted-map ...`, runs the example and compares nothing, and trailing whitespace does not count. A result that does not read as one form, with no `...`, is `L0354`, at the example.
- A paragraph runs only when every line of it reads as forms, each form ends its line, and it holds an arrow. A `;` after a form or a result starts a comment, as in code, and a line that starts with `;` makes its paragraph prose. A paragraph of prose and a fenced code block never run: fence an example to show it without running it.
- A fence follows Markdown: it opens on three or more backticks or tildes, and closes only on a line of the same character, at least as long, with nothing else on the line.
- Only a module's first module docstring runs, because it is the only one that counts.
- An example reads in the scope of its module, with the module's private names and imports.
- `(doctest module)` at the top level of a module also runs the examples of the module at `module`, in the scope of the module that writes it. `prelude/tests/` uses it, one line per prelude module that holds an example, because `knave test` loads the prelude's modules without running their examples. Naming a module whose examples already run adds nothing.

A non-empty untested list does not change the exit code. `prelude/tests/` holds the prelude's own tests, one module per prelude module, outside the embedded prelude, and a test in `crates/knave/tests/cli/test/untested_exports.rs` runs `knave test prelude/tests --untested prelude` and records the report.
