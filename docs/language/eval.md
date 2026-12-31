# Eval

## Run forms with `knave eval`

`knave eval <file> <forms>` checks a module, then runs forms once in its scope ([RFC 0047](../../rfcs/0047-first-repl.md)). `<forms>` is one argument that holds one or more forms.

- `eval` reads the module's text from `<file>`. With `--stdin`, it reads the text from standard input, and `<file>` still names the module.
- `eval` checks the text as `knave check` does, so a module with no `main` checks. It resolves `use` from `--root <directory>`, which defaults to the project's source root when `<file>` is inside it, and otherwise to the directory of `<file>`.
- The forms are the body of a generated `main` in the module's scope. That `main` ends with `(do)`, so every form is a statement.
- The generated `main` is the program's entry. No source name refers to it, and it takes the Rust name `main`. A module's own `main` is checked as `check` checks it, does not run, and becomes `main_2` in Rust if a form calls it.
- A form sees every definition of the module and of the prelude. Every rule of a body holds, so `(println 1) (* 5 2)` prints `1` and then `10` and a definition as a form is `L0208`.
- The forms run once, in order, in one program, so one call pays one rustc run.
- Nothing persists between two runs. A `def` whose value is computed runs again in each run that uses it.
- The program reads `eval`'s standard input, as under `run`.

**A form's result prints by its type:**

| Result | Output |
| --- | --- |
| `unit` | nothing |
| a type that `prn` accepts | the value, as `prn` prints it |
| any other type, such as a closure or an `iterator` | a `note` on standard error that names the type and the trait it lacks |
| a type still open after inference, such as `none` | `L0407` on the innermost open value, with a fix that wraps that value in `the` |

**The forms are their own source, named `<eval>`, so a diagnostic points at the form.** `--line <n> --column <n>` give the position where the forms start in the module's text. Lines and columns count from 1, and columns count UTF-8 bytes. The forms then MUST be the module's text at that position, or `eval` exits 2. Their diagnostics carry the module's name and the forms' own lines.

**With `--line` and `--column`, each form's place in the module decides what happens to it:**

| The form | `eval` |
| --- | --- |
| is a definition at the module's top level, or inside a top-level `do` | checks the module, prints a `note` that the module defines the form, and runs nothing for it |
| is a top-level `do` that holds a definition beside other forms | reports `L0207` on each other form, as `check` does |
| is any other form at the module's top level | leaves the form out of the module check and runs it |
| sits inside a definition | keeps the form in that definition for the module check and runs it again, where it sees only the module's definitions and the prelude |

**If a top-level form of the module has an error, `eval` sets the form aside, and runs the evaluated forms unless they reach it** ([RFC 0109](../../rfcs/0109-eval-sets-aside-broken-definitions.md)).

**`eval` knows every name that a `use` brings in, or it runs nothing** (decision rm-f56c in RFC 0109). A `use` hides its names in each of these cases:

- The `use` is malformed, or its module is not found or cannot be read.
- The module does not export a name of the `use`.
- The definition behind such a name does not expand, such as a trait with an unknown type in a method.

A `use` in a library that the module loads counts too. `eval` then checks no evaluated form, reports the errors of that `use` as `check` prints them and exits 1: with a misspelled `(use shapse color)`, even `(* 3 2)` does not run. A library that expands but has a type error hides no name, so the steps below decide.

**`eval` finds what the evaluated forms reach in these steps:**

1. `eval` checks the module without the evaluated forms, as `check` does. A module that checks takes this one round. `eval` prints no [lint](lints.md) and stops for none, at any level. A type that only the evaluated forms would fix is an error too.
2. `eval` locates each error at a top-level form of the module, by the prompt's rule of [locating an error](prompt.md). An error inside the evaluated forms, or at no top-level form, is the evaluated forms' own error.
3. A form reaches each top-level form that defines a name it uses, directly or through other top-level forms. It also reaches these forms:
   - each form that fails and would define or import a name that it uses, whether the name is a value, a macro, a type or a case. The prelude or a sound `use` MAY give the same name: `(inc 1)` reaches a failed `(defn inc)`
   - each macro call that fails before `eval` can tell what it defines, if the call writes a name that the form uses. The next list says which names a call writes
   - each `impl`, `derive`, `type`, `text-view` and `document` of a trait, a type or a name that it uses and that the module defines or imports. Such a form belongs to every name that its text lets `eval` find, even when the form is malformed: `(type f)` belongs to `f`. An `impl` whose trait `eval` does not find belongs to the traits of the methods that it writes
   - if it uses a name from any `use`, each form that fails and gives, or may give, an `impl`, a `derive` or a `text-view` of a type from outside the module for a trait from outside the module. The paragraph on a failed `impl` below says which forms may give one
   - as a `document`, the definition of the term that it documents
   - the struct that declares a field it reads or sets, unless several forms declare a field of that name. A `defstruct` declares each field it writes, even when it fails, and counts once
   - for a field that nothing declares, each form that fails and could declare fields
   - the `defenum` that fails and writes a case that one of its patterns names, bare or at the head of a list. A call of the module's or an import's macro that fails before it defines anything counts as such a `defenum`, and as such a `defstruct`
   - through a `use`, the module that the `use` loads, and every module that one loads
4. If the evaluated forms have an error of their own or reach a form that has an error, `eval` reports those errors as `check` prints them, runs nothing and exits 1.
5. Otherwise `eval` sets aside each form that has an error and each form that reaches one, and starts again from step 1 with the rest. Once the rest checks, `eval` checks it together with the evaluated forms and runs them. A removal can break another definition: `(def nothing none)` is `L0407` once the only use that fixes its type is set aside.

**A failed macro call writes each name after its head, at any depth,** whether the module, a `use` or the prelude gives the name:

- `(tpye f (fn (float) float))` stops the forms that use `f`.
- `(defnn f (x) (+ x 1))` also stops the forms that use `+`.
- A call that writes a trait also writes the methods of the trait. A keyword such as `:x` counts as `x`.
- A call that writes a type of the module also stops the forms that use only its constructor or its fields.
- `eval` knows that a malformed `(defn h x (g x))` defines `h`, so that form does not stop the forms that use `g`.

**A failed `impl` of a type from outside the module, for a trait from outside the module, stops every form that uses a name from any `use`.** Such a form can hold a value of the type without naming it, and the value can print or compare in another way without the `impl`.

- With `(use lib point)`, `(use other mk)` and a malformed `(impl show point ...)`, the form `(mk)` stops, even though it names neither `show` nor `point`.
- An `impl` counts unless it names a trait or a type of the module, and so do a `derive` and a `text-view`. A name that `eval` cannot find counts as one from outside.
- An `impl` or a `derive` that names no type that `eval` can find, such as `(impl show pont ...)`, also stops the forms that use a type of the module.
- A failed macro call counts if it writes the name of an imported type or trait: `(imp show point ...)` stops the same forms.
- A `use` counts if its library fails and gives such an `impl` of a type and a trait that the library does not define.
- A form that uses no imported name runs. The prelude needs no `use`, so its names do not count.

**A `use` that `eval` sets aside changes nothing about how `eval` treats a later error,** which is an error that `eval` first finds in a later round.

The error belongs to the form that holds it: `eval` reports the error if the evaluated forms reach that form, and prints it as a note otherwise.

**A lost `impl` adds one error to these.** A library that `eval` sets aside takes its `impl`s with it, so a form can fail only because the module lost one.

If `eval` reports a later error that a lost `impl` can cause, it reports the error of the library beside it as an error and not as a note. An error of the evaluated forms themselves counts as a later error.

These later errors are `L0401`, `L0404`, `L0423`, `L0446` and `L0472`. Beside any other error, such as an ownership error, the error of the library stays a note.

**Each error that `eval` does not report as an error is a `note` with no code,** such as `` `eval` set aside `f`, which does not check ``. The note marks the error's place and carries the error's title. A form set aside only because it reaches another one gets no note. The program's exit code stands.

```lisp
(defn f (x) (+ x "one"))
(defn g (x) (* x 2))
(defn h (x) (f x))
```

Here `(g 1)` prints `2` beside a note about `f`. `(f 1)` and `(h 1)` report the `L0404` of `f`.

| Exit code | When |
| --- | --- |
| 1 | the forms have errors or reach a form of the module that has one |
| 2 | a usage error |
| 128 + N | signal N stops the program: `eval` dies by signal N, as `env` does, so a closed output in `knave eval f '(g)' \| head -1` shows 141 |
| the program's code | otherwise |

**`knave run <file>` ends as its program does.** It exits 1 if the program has errors, and otherwise exits with the program's code or dies by the program's signal, as `eval` does. A platform without signals keeps the program's code.

**`eval --json` writes one JSON object per line on standard output, so an editor can tell output, values and diagnostics apart** ([RFC 0049](../../rfcs/0049-eval-amendments.md)). With `--id <text>`, every object also carries `id` with that text. `--id` requires `--json`.

| Object | Carries |
| --- | --- |
| `out`, `err` | the program's standard output and standard error, as they stream |
| `value`, with `form` | one form's result, as `pr-str` prints it, and the number of the form from 1, definitions included |
| `diagnostics` | the diagnostics of one report, notes included |
| `status`, with `exit` | `"done"` and the exit code, as the last object, which is 128 + N before `eval` dies by signal N |

- Each diagnostic carries `severity`, which is `error`, `warning` or `note`, `code`, which a note lacks, `message`, `file`, `line`, `column`, `end_line`, `end_column` and `rendered`, the plain text that `eval` prints without `--json`.
- Lines and columns count from 1, and columns count UTF-8 bytes, as `--line` and `--column` do. The end is one past the span.
- A form that prints its result becomes `(print-value form)`, where `print-value` is one generated function, `(fn (value) (println "<marker>" (pr-str value)))`, with `println` and `pr-str` resolved in the prelude's scope.

  It is generic over the value, so one function prints forms of every type, and it emits one `println!` with no added `String`: `(square 3) (->point :x 1 :y 2)` emits `print_value(&square(3)); print_value(&Point { x: 1, y: 2 });` through `fn print_value<A: crate::rt::Show>(value: &A)`.

  With one printed type the function takes that type.

  The argument runs before the marker prints, so a form's own output comes first, and its temporaries live until the value prints.

- `eval` sends the program's standard output as `out` up to a marker, and the rest of that line as `value`. It holds back an end of the output that could start a marker until the next read shows whether it does.
- A `unit` result and a result without the printing bound get no marker and no `value`. The second gets its note in `diagnostics`.
- A usage error, such as a missing file or forms that are not the module's text at `--line` and `--column`, writes no JSON object: it prints to standard error and exits 2. A build environment that fails, such as a missing `rustc`, prints its error to standard error and ends with `status` and exit 2.
