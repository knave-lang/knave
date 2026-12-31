# Writing diagnostics

This guide covers every error the compiler prints. A diagnostic uses rustc's layout and the tone of Elm's error messages.

## Layout

**Build every diagnostic from these parts, in this order:**

| Part | Content | Required |
|---|---|---|
| Header | `error[L0001]: title`, or `warning[L0001]: title` for a warning | yes |
| Location | `--> path:line:column` | yes |
| Primary label | A caret under the exact form at fault, with a short message | yes |
| Secondary labels | Other forms that explain the error, such as the earlier definition of a duplicate name | no |
| Notes | `note:` lines that state facts the reader needs | no |
| Help | `help:` lines that state a fix | yes, if a fix exists |
| Pointer | `= note: run `knave doc <code>` for an explanation`, the last line | yes, for a code of the code table |

**`DiagnosticRenderer::render` adds the pointer, never a stage's problems type.** It follows the code, not the severity, so a warning gets it too. A rustc code, a note-severity diagnostic, which has no code, and a code outside the tables of `crates/expand/src/diagnostic/code.rs` and `crates/expand/src/diagnostic/code/` get none. Every code of the tables has an explanation, and a test checks it.

A warning does not stop the build: the compiler prints it and continues.

**A diagnostic about a folder labels the folder, not a file.** Its location is the folder's path with a trailing `/`, as `--> src/`, with no line, column, excerpt or label text, and `knave lint <path>` prints it when the folder is the path or lies under it.

**The CLI colors diagnostics only when standard error's color decision is to color.** [docs/language/colors.md](language/colors.md) states the decision.

**The CLI prints every diagnostic, in source order.** No flag and no output target limits the number.

```text
error[L0201]: cannot find `distnce` in this scope
 --> src/main.knv:4:10
  |
4 |   (print (distnce origin target))
  |           ^^^^^^^ not found in this scope
  |
help: a function with a similar name exists
  |
4 |   (print (distance origin target))
  |           ~~~~~~~~
  = note: run `knave doc L0201` for an explanation
```

## Tone

**Write the title as a plain statement of what is wrong.** Write "cannot find `distnce` in this scope", not "unresolved symbol".

**Point the primary label at the smallest form that is wrong.** A label on a whole function hides the fault.

**If a fix exists, give it in `help:`.** If the fix is an edit, show the replacement text. A help that only points at an old spelling of a form or a name is a migration aid, which `AGENTS.md` forbids.

**Use the names the user wrote.** Never show a Rust name such as `make_point` in place of `make-point`.

**Print a type by its shown name.** A type the compiler prints, in a message, a label, a note, a help or a list of implementors, is `int` or `float`, never `i64` or `f64`. A name the user wrote prints as written: a message that quotes a written `i64` keeps `i64`. Relayed rustc text keeps Rust's spelling.

**Print every type of a message through `TypeDisplay`.** **Print a struct or an enum that the message names on its own through `NameDisplay`, which `TypeDisplay` also uses.** The rule also covers an enum that a message names as the first part of a case, as in `shape/circle`. The rule does not cover the last part of a case alone, such as `circle`. If the help tells the user to write the name as code, print the bare name instead. If a help or an edit gives the user code to write that holds a type, print that type through `TypePaster::paste_as_code`, which prints bare names. If a help names a type that the user writes in a named place, as in ``give it the owned type `point` ``, print that type in the same way. If one message both talks about a type and gives it as code, print it through `SuggestedType`: `shown` is the type that the message talks about, and `written` is the code. `NameDisplay` records the module of each name in the text. `FinishedMessage` reads the title, the labels, the notes and the helps together. It writes the module path before each name that types from different modules share, as in ``expected `map/point`, found `screen/point` ``. It leaves every other name bare.

**If a text that `TypeDisplay` or `NameDisplay` prints goes outside a diagnostic, such as an `infer` text, call that type's `outside_messages`.** Such a text never passes through `FinishedMessage`.

**If a message compares types, print the compared types through `SpelledApart`.** It spells text by its representation where two of them would print alike.

**If a name does not resolve, show at most one suggestion.** The first of these rules that finds a name decides:

1. A `foreign-names` statement of the prelude or the program names the unknown name, as [Foreign names](language/foreign-names.md) says. The help names the languages that use the name, as in ``to build a vector, knave uses `vec`, which Clojure, Common Lisp, Scheme and Racket call `vector` ``.
2. The closest name by edit distance. If no candidate is within a third of the name's length, leave out the suggestion.

**If the fix for a foreign name is more than another name, show the `:help` of its statement and no replacement.** The help starts with the languages, as in ``knave has no `return`, which Rust, Python and JavaScript use: a body's last form is its value, so write the value last``.

**If the error is inside macro output, name the expansion.** Add `note: in this expansion of` followed by the macro name, with a label on the user's macro call. When a macro expands to an `if`, a note about the `if`'s test or branches names the user's macro instead of `if`.

**Never blame the reader.** Describe the code, not the person.

## Codes

**Give each diagnostic its own code with the `L` prefix.** The first digit groups codes by stage, except that a lint takes an `L08xx` code whatever stage reports it:

| Range | Stage |
|---|---|
| `L01xx` | Reader |
| `L02xx` | Names, modules and hygiene |
| `L03xx` | Macros |
| `L04xx` | Types |
| `L05xx` | Ownership |
| `L06xx` | Emitting, building and running in the interpreter |
| `L07xx` | The project file |
| `L08xx` | Lints, whatever reports them; the project file's `lints` section sets each lint's level |

**Keep rustc's own code on an error that rustc reports.** Add `note: reported by rustc` and rewrite every Rust name in the message to the name the user wrote.

**Name the definer the user wrote.** A definition inside a body is `L0208`, and its title names the head of the outermost macro call that the user wrote around the `def` or `struct`: `(defn inner () 1)` in a body reports `` `defn` can only appear at module level ``, a `deftest` reports `deftest`, and a user macro over `defn` reports the user macro. A `def` or `struct` that the user wrote keeps its own name.

**Name the prelude form that wrote a kernel definition.** An error of an `enum`, `trait`, `rust-type` or `rust-trait` that a macro expanded to names the macro, read from the macro origin, so `(deftype (pair a) (rust "{item}"))` reports ``a `deftype` template cannot name `item` ``, and the help of a malformed form gives the kernel form's shape. When a prelude definer is in the expansion, that shape starts with the macro's name and spells a Rust template as a `(rust "...")` clause, as in ``write it as `(deftrait name (rust "Path") ...)` ``. An error that has no such form to read, as a `with` outside a Rust trait, names no definer.

**Name a repeated test at the second `deftest`.** A second test of one name in one module is `L0333`, ``test `pads` is defined more than once``, with its primary label on the second test's name and a secondary label on the first, and the help `rename one of the tests`.

**Label a misplaced test on its name.** A `deftest` in a file of a project outside `tests/` is the lint `L0810`, ``test `restocks` lies outside `tests/` ``, with its label on the test's name and a help that moves the test into `tests/` and tests the module through the functions it exports. In `tasks/` the help moves the code the test tests into a module under the source root instead, since a file under `tests/` reaches no task module.

**Name a repeated task at the second `deftask`.** A second task of one name is `L0356`, ``task `serve` is defined more than once``, with its primary label on the second task's name, a secondary label on the first, and the help `rename one of the tasks`. A label never points at the source that `knave task` generates.

**Label a task's own definition errors on the form at fault.** A task name that is not kebab-case is `L0357` on the name, a positional parameter after a flag is `L0358` on that name, a `deftask` outside `tasks/` is `L0359` on the task's name, a flag named `:help` is `L0360` on the keyword, a task whose only form is a string is `L0361` on the string, and a task whose result type stays open is `L0362` on the task's name, each with a help that states the fix.

**Point an unreadable example at its code.** A docstring example whose result does not read as one form is `L0354`, with its primary label on the example's code and a help that names the fenced code block.

**Point unreadable docstring code at its first line.** Docstring code that does not read is the warning `L0109`, which `knave fmt` and `knave doc --write` report with the primary label on the first line of the code and a help that names the fence's language. When the code that does not read follows a result and closes more lists than it opens, the help says to indent the result's later lines deeper than the code instead. The formatter and the doc writer leave that code as written, and the warning does not change the exit status.

**Point a missing shape module at its `use`.** A `use` of a formatted file whose module `knave fmt` cannot find is the warning `L0263`, with its primary label on the module path and a help that says where `fmt` searches. `fmt` reports it once per run for each module and search root, and not for a file whose project does not load, whose own warning names the cause. The warning does not change the exit status.

**Point a partly labeled call at the argument outside a pair.** `L0338` puts its primary label on the first argument that no `:field value` pair holds, with "this argument has no label" on a value and "this label has no value" on a keyword.

**Report each error once.** A macro can copy one form of its input into several places of its output, so the expander drops a recovered error, or an error of a form that a top-level `do` splices, that repeats an earlier error of the same top-level form with the same code, title, labels and notes. Of the copies, it keeps the one with the most helps. An error or a warning whose description holds `:once-per definition` reports once per program, at its first call in source order, because its cause lies in the macro's definition. The type stage does the same for the diagnostics of a whole program: a macro's output can give two forms one location, so two errors can match exactly. When a definition's written signature does not lower, the type stage checks the body without it and drops the error that ends the body when it has the signature error's code and title, such as a read of a field that a `has` bound names and no struct declares.

**Report a missing annotation only when no other error explains it.** A `type annotations needed` error is often a symptom of another error, so the type stage drops it in each of these cases:

- An error lies in its definition, or in a definition that its definition reaches.
- An error lies in a type or trait declaration, in the implementor or an associated type of an `impl`, or outside every definition. An `impl` method is a definition of its own, so an error in its body falls under the first case. A form that a macro's template writes takes the location of the macro call, so when a template writes a method and also the implementor or an associated type, an error in the method's body also lies in that part of the header.
- Its open type is part of the type of a definition that another definition refers to, such as a `def` value or the `_` of a written signature, and the program has an error. The definitions that refer to it can fix that type. The same holds for an open type that bounds tie to such a type, directly or through a chain of bounds, such as the result of a field read, the argument of a trait or an associated type: what fixes the shared type fixes the tied one too.
- Its open type comes from a field read that an `L0440` asks the signature to declare, whether that `L0440` is reported or held back behind another error.
- Its open type comes from an inferred field read that the check has not settled, and the check refuses a read. A refusal keeps every other read of that check from settling.

Every other missing annotation is reported beside the program's other errors.

**Report an unresolved type variable once, at the innermost value whose type holds it.** The type stage visits a value's parts before the value. On a call it visits the arguments, then the call, then the callee, so a callee reports only a variable that neither an argument nor the result holds. Variables that inference merges later count as one, and a variable that the final trait obligation pass fixes reports nothing and takes its fixed type.

**Wrap the labeled value in `the`.** The help of `L0407` is a fix that writes the value's open type around the value, with `_` for each unresolved part. If the label's text is not a value the user wrote, such as a binder or a form inside a macro's expansion, the help names `the` and a `type` signature in words. A value that an annotated `local` or a `the` already holds labels that form, with the same help.

**Name the parameter that a bound cannot fix.** A bound whose implementor is known, whose second type holds the open type of an unannotated parameter, and whose implementor no row fits or two or more rows fit, is `L0407` titled ``cannot infer the type of `item` ``, with its primary label on the implementor, a secondary label on the parameter, a note that lists the rows tried and a help that writes the parameter's type, which takes the open part from each fitting row's second type when rows fit. It shows no help of the trait: that help is about the second type, which the user has not written.

**Say so when no annotation can help.** Variables of a `where` that nothing holds report one `L0407` at the definition, with the primary label on the definition's name, a secondary label for each variable on the binder of the `where` whose bound names it, or on its own binder, and a help that says to name the variable in a parameter or the result, or, in a function's `where`, to remove it. A `rust` template's report says that no use of the template can fix the variable. A call of that definition reports nothing more.

## Tests

**Add a fixture and a snapshot for every new diagnostic.** Place the fixture under `crates/knave/tests/fixtures/`, in the directory of the stage that reports it. Use fake data only.
