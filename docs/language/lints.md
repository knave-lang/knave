# Lints

## Rules and levels

**`knave lint [path]` checks a program as `knave check` does, then runs the lint rules over each definition and each module of the program's own modules and prints their warnings** ([RFC 0069](../../rfcs/0069-lint.md)).

It prints the warnings of `knave check` first.

In a project, `knave lint` with no path, or with `.` at the project root, lints every `.knv` file of the project, each in the program it belongs to:

- the entry and every module it reaches
- the library root and every module it reaches, when the entry's program does not load it
- the test program that `knave test` composes from `tests/`
- the task program that `knave task` loads from `tasks/`
- each other file, under the source root or outside it, checked as its own entry

It skips hidden folders, nested projects and the build folder, as `knave doc --write` does.

`knave lint <directory>`, relative to the current folder from anywhere in the project, lints the same programs and prints only the warnings of files under the directory, and `knave lint <file>` in a project lints them and prints only that file's warnings, whether the file is the entry, a test, a task or another module.

A warning on a module that several programs reach prints once, and only when every program that reaches the module reports it, so a definition that the test program leaves unused but the entry uses stays silent.

A program with an error prints its errors and runs no rule, the other programs are still linted, and `knave lint` exits as `knave check` does, so an error anywhere in the project fails a lint of any file or directory of it.

While any program fails, `needless-type` tries no declaration and `needless-derive` tries no form, because only every program together can show one needless, and `exported-for-tests` reports nothing, because the failed program can hold a reader.

It exits 1 when it prints a lint, a warning with an `L08xx` code, whether `knave check` or a rule reports it, and 0 when it prints none ([RFC 0073](../../rfcs/0073-lint-exit-and-lints-section.md)).

A warning that is no lint, such as `L0217`, leaves the exit code at 0.

The project file's `lints` section sets each lint's level, and the level holds in every command that prints the lint:

| Level | Prints | `knave lint` exit | `check`, `build`, `run`, `test` exit |
| --- | --- | --- | --- |
| none written | yes | 1 | 0 |
| `warn` | yes | 0 | 0 |
| `allow` | no | 0 | 0 |
| `deny` | yes, as an error | 1 | 1 |

A lint with no written level takes its default level, and a lint with no default behaves as the "none written" row.

`prelude/lint` states every default level, one `(lint-default <lint> <level> [<threshold>])` entry per lint, such as `(lint-default needless-type allow)`.

The threshold is the lint's default limit, as in `(lint-default folder-modules allow 15)`, and a lint whose entry gives none takes no threshold in a project file either.

`knave` reads those entries when it is built and saves them with the prelude, so every command that reads a project file knows each default without loading `prelude/lint`.

A default that names an unknown lint or an unknown level, that gives a malformed threshold, or a second default for one lint, stops `knave` from building.

`prelude/lint` gives `L0809` `needless-type` the default `allow`, so it stays off until the `lints` section turns it on with `warn` or `deny`, because finding it costs about one more check of the program for each `type` declaration that it tries and keeps.

At `allow`, `knave lint` runs none of those checks.

It gives `L0811` `needless-derive` the default `allow` as well, so a project that does not turn it on pays no check for its `derive` forms.

It gives `L0817` `folder-modules` the default `allow` too, because how many modules one folder can hold is each project's choice ([RFC 0084](../../rfcs/0084-folder-modules-and-lint-defaults.md)).

`L0217`, `L0249`, `L0251`, `L0256` and `L0259` have no level: they print, except in a library's task program, which prints no warning, and never change the exit code.

The rules are knave code in `prelude/lint`, which `prelude.knv` never imports and only `knave lint` loads, and each rule's docstring explains it.

A file of a project's own `prelude/` directory never replaces `prelude/lint`.

`knave check` and `knave build` run no rule of `prelude/lint`.

A rule reads each definition read back as kernel forms, with each symbol that names a binding referring to the binding that expansion resolved, and a kernel form's head referring to none.

The read-back drops the scopes that expansion gave each symbol and gives each binding one fresh scope, numbered after every scope of the expansion of `prelude/lint`, so no symbol that a rule writes can name a binding of the program.

A rule's table holds each definition as `knave expand` prints it, except that a Rust template keeps only its text, a parameter keeps only its binder, and a repeated name keeps its spelling instead of an `_N` suffix.

A `quote` holds its datum as written, so a name inside it reads no binding.

The table's entries run in the order `knave expand` prints their forms, each list's entry before the entries of its parts, so the head of a list, such as a call's callee, is the entry right after the list's.

A rule on a module can also read the module's source as written: the table that the reader read, with an entry for each form in source order, each macro call as written instead of its expansion, and each list's entry before the entries of its parts, those of a `quote` included.

Each of those entries also holds the number of lines that its form spans.

A symbol there refers to no binding, so a rule matches a head by its name.

`knave lint` reads a source for the rules only if `source-rule-names` of `prelude/lint` names a rule.

The rules that it names run together, in one call of `check-source` per module.

The rules that `definition-rule-names` names run together too, in one call of `check-definition` per definition.

Every other rule of `rule-names` runs once per module, in a call of `check-module`.

Each rule of `project-rule-names` runs once per project, over its folders, in a call of `check-project`.

Each call gets the macro step limit of one top-level form, `StepBudget::DEFAULT_LIMIT`.

If `check-source` or `check-definition` passes that limit, `knave lint` drops the warnings of the call and runs each of its rules alone with `check-rule`, under the same limit for each.

`L0805` then names only the rules that pass the limit alone.

A lint's `L08xx` code says that it is a lint, not which stage reports it, though a code's first digit names the stage of every other diagnostic.

| Code | Name | Warning |
|---|---|---|
| `L0801` | `unused-binding` | A `local` or `let` binding that nothing reads, labeled at the binder. |
| `L0803` | `unreachable-arm` | A `match` arm that an earlier arm covers. `knave check` and `knave build` print it too. |
| `L0804` | `missing-bang` | A function that changes an argument but whose name does not end with `!`. `knave check` and `knave build` print it too. |
| `L0805` | `rule-skipped` | A rule that passes its step limit on a definition or a module stops there, and the definition or module gets one `L0805` that names every rule it skipped. |
| `L0806` | `unused-parameter` | A parameter of a `fn` that nothing in its body reads, labeled at the parameter. |
| `L0807` | `unreachable-definition` | A private top-level definition that nothing reachable reads, labeled at its name. |
| `L0808` | `unused-import` | A name of a `use` that no lookup of the program resolves to, labeled at the name, or the whole `use` when none of its names is used. |
| `L0809` | `needless-type` | Off unless the `lints` section writes `(needless-type warn)` or `deny`, because finding it costs about one more check of the program for each `type` declaration that it tries and keeps. |
| `L0810` | `test-outside-tests` | A `deftest` in a file of a project outside its `tests/` directory, labeled at the test's name. |
| `L0811` | `needless-derive` | Off unless the `lints` section writes `(needless-derive warn)` or `deny`. |
| `L0812` | `exported-for-tests` | An exported function or value of a project that at least one definition outside its module reads, when each such reader is test code, labeled at its name. |
| `L0813` | `nesting-depth` | The fourth of four nested decision forms, labeled at its name. |
| `L0814` | `function-arguments` | A `defn` of more than 3 parameters, labeled at its parameter list. |
| `L0815` | `module-lines` | A module whose file holds more than 150 lines, labeled at the start of the form that `L0805` labels for a module. |
| `L0816` | `function-lines` | A `defn` that spans more than 15 lines, labeled at its name. |
| `L0817` | `folder-modules` | A folder of a project that directly holds more `.knv` files than the threshold, 15 by default. Off unless the `lints` section writes `(folder-modules warn)` or `deny`. |
| `L0818` | `unused-value` | A form before the last one of a body that only computes a value, labeled at the form. |
| `L0819` | `loop-without-recur` | A `loop` whose body never calls `recur`, labeled at the `loop`. |

`L0801`: A parameter of a `fn` applied where it is written, as the head of a call, is such a binding, so both shapes of `loop` report here.

`L0801`: A binder whose name starts with `_`, or that a macro's expansion introduced, is left out.

`L0801`: A read inside a closure counts.

`L0801`: A read that a macro discards, as in `(ignore unused)` with a macro `ignore` that expands to `(do)`, is no read, because the program that runs never reads the binding.

`L0805`: A definition is labeled at the definition.

`L0805`: A module is labeled at its first form: its first item, or its first `use` when it has no item.

`L0805`: A module with neither is labeled at the start of its file.

`L0805`: The other rules still run.

`L0805`: A definition whose `kept-definition?` check in `prelude/lint` passes the step limit is kept, with no `L0805` of its own.

`L0806`: It covers every function, `defn`, closures and `impl` methods included, so its help offers only the `_` name.

`L0806`: A parameter whose name starts with `_`, that a macro's expansion introduced, or that the compiler named, as in a trait's default method, is left out.

`L0806`: A `fn` applied where it is written binds locals, which `L0801` reports.

`L0806`: A read inside a nested closure counts.

`L0807`: The roots are the exported definitions, `main` of the entry module, every definition a macro or the compiler wrote, every definition the expander ran at compile time, every definition that a macro body of a written module names, directly or through the definitions it names in turn, every private definition another module reads, and every definition whose name starts with `_`.

`L0807`: A definition read only by itself is reported as never used.

`L0807`: A definition that other unreachable definitions read is reported too, with a second label at its first reader and a help that names its direct readers, which are reported too.

`L0808`: A lookup whose answer can change the expanded program uses the name it resolves to, and a lookup of a constructor, variant or method that a name brought in uses the name.

`L0808`: A lookup that only asks, such as the one behind a "did you mean" help, uses nothing.

`L0808`: A macro's question about a name uses the name when the import can change the answer: `pattern-head?` when it answers yes, and `expand-call` when the name is a macro or the import hides a macro of that name.

`L0808`: A template in a written macro's body, or in a definition that body reaches as `L0807` counts it, uses each name it holds, whether or not anything calls the macro.

`L0808`: A docstring link of the module uses the name it names, and the name that brought in the constructor or method it names.

`L0808`: Every name a module brings in is used when the module holds a `doctest`.

`L0808`: A `use` whose module the module names by its path, in its own forms or in a macro that another module runs, is reported name by name, so that its fix keeps the `use`.

`L0808`: A `use` with no names, a name that brings in only a macro, a name that starts with `_`, a `use` whose head or path a macro wrote, a name a macro wrote, and a name written outside the `use` form are left out.

`L0808`: A `use` that a macro rebuilt from a written form is reported name by name, unless the macro places it at the written form with `located`, which counts it as written.

`L0808`: A left-out name it lists keeps it from counting as wholly unused.

`L0808`: A `use` that reached expansion through a macro call, passed through, rebuilt or placed with `located`, gets no help, because its fix belongs in that call.

`L0808`: Two `use`s of one binding count as used together, since a lookup marks the binding, not the `use`.

`L0809`: A function's `type` declaration whose removal, together with every other such declaration, leaves every printed signature and the emitted Rust unchanged, labeled at the declaration, with a help that removes it.

`L0809`: A declared `(ref x)` parameter that inference would pass by value, because its type is small enough to copy, still counts, and the help names each such parameter.

`L0809`: A declaration of a module other than the entry module must also be removable in its module checked alone, as `knave doc --types --file` checks it, leaving the type of every function that the module defines unchanged.

`L0809`: When `knave lint` lints several programs of a project, a declaration must be removable in every program that holds it.

`L0809`: A declaration that writes a lifetime, one that a macro wrote, a `def` annotation and a docstring example are left out.

`L0809`: A declaration is left out without a trial if its function's own definition, with every other declaration kept, reports an error without it in the first check and asks that check for nothing more from the rest of the program.

`L0809`: To find those declarations, each linted program with a declaration to try pays for one more check and one more round of checking, whatever the number of its declarations.

`L0809`: A function that is mutually recursive with another function whose declaration the lint tries, that reads a value whose type is still open, or that calls a [function copied for each struct](structs.md#functions-copied-for-each-struct), always gets its trial.

`L0809`: Only `knave lint` runs those checks: `knave check`, `knave build` and `knave run` run none.

`L0810`: Every command that checks the program prints it, `knave test` included, and at `allow` and `warn` the test still runs.

`L0810`: Its help moves the test into `tests/` and tests the module through the functions it exports; in `tasks/` it moves the code the test tests into a module under the source root and tests that module from `tests/`.

`L0811`: A `derive` form whose removal, together with every other such form, keeps each trait it gave its type, every printed signature and the emitted Rust apart from its `#[derive]` lines, labeled at the form, with a help that removes it.

`L0811`: Inference may add `eq`, `hash` and the traits with a `structural` clause, such as `show`, and that still counts.

`L0811`: A form that lists a trait inference never gives, such as `debug`, `partial-ord` or `ord`, a form on a type that a program changes in place, a form on a `copy` type and a form that a macro wrote are left out without a check.

`L0811`: A form whose removal would add `clone`, `copy` or `partial-eq` stays silent after its check.

`L0811`: A `copy` type stays silent because a program that `knave lint` does not see, such as a dependent of a `:lib` or a docstring example, could change it in place.

`L0811`: When `knave lint` lints several programs of a project, a form must be removable in every program that holds it.

`L0811`: Only `knave lint` runs those checks, one check of the program when every form it tries can go: `knave check`, `knave build` and `knave run` run none.

`L0812`: Test code is a `deftest`, every definition of a file under `tests/`, and every definition that only test code reaches.

`L0812`: `knave lint` reads every program of the project together to decide it, so one reader in any program, such as the entry's, a task or a file that no other program reaches, keeps the definition silent.

`L0812`: The library root, `src/lib.knv` or the file that `:lib` names, states what a library makes public: a name that it exports counts as used, wherever it is defined, and every other export of the library is checked, one that another project loads by its path, as in `(use hints/labels label)`, included.

`L0812`: A `main` outside `tests/`, because `knave run` can start any file, a definition that macro code runs or names as `L0807` counts it, and a name that starts with `_` count as used too.

`L0812`: A definition of a file under `tests/`, a definition of a library that the project uses, a private definition, a type, a struct, an enum, a trait and a macro are left out.

`L0812`: When code outside the tests uses the definition in its module, the help removes it from `export` and tests it through the exported functions that use it.

`L0812`: Otherwise the help removes the definition and its tests.

`L0812`: The rule runs only in a project, and while any program of the project fails it reports nothing.

`L0813`: The decision forms are `if`, `when`, `unless`, `cond`, `match`, `let-match` and `let-try`.

`L0813`: A closure, a `let` and a call add no depth, and a decision form inside one still counts.

`L0813`: A form nested deeper inside a reported one is not reported.

`L0813`: A decision form that a macro's expansion adds does not count.

`L0814`: A list of keyword parameters counts its keywords, not their types, and the `...` of a template does not count.

`L0814`: A closure, a method and a macro are left out.

`L0815`: Every line counts, docstrings, comments and blank lines included.

`L0816`: Every line from its `(` to its `)` counts, its docstring, comments and blank lines included.

`L0813` to `L0816` are the size rules.

The size rules measure the source as written, so they know a form by its name alone, and `L0813`, `L0814` and `L0816` read nothing inside a `quote` or a `comment`.

A project cannot change the limits of the size rules, but its `lints` section sets their levels.

`L0817`: It counts the files that `knave lint` lints, so the project's top folder, `tests/`, `tasks/` and `examples/` count, and the project file, hidden folders, the build folder and nested projects do not.

`L0817`: A file in a subfolder counts for that subfolder alone, and a folder that the walk reaches both directly and through a link counts once, at its direct path.

`L0817`: The warning is located at the folder, as `--> src/`, so `knave lint <path>` prints it when the folder is the path or lies under it.

`L0817`: It still runs while a program of the project fails, because the count reads no program, and reports nothing when a folder of the project cannot be walked.

`L0817`: A file linted outside a project has no folders to count.

`L0818`: The bodies are those of a `do`, a `fn` and a `match` arm. The last form of a `do` or a `let` whose own value is dropped counts too.

`L0818`: It reports a literal, a name, a `quote` in macro code, a `fn`, an `infer`, a field read, a new struct by field name, a case of an enum, a `ref`, a `mut`, a `deref`, an `assoc`, each `map-at` read, and a call of an operator or of a function that only builds a struct.

`L0818`: An operator is a function whose `rust` template only applies Rust's operators, such as `+`, `=` or `not`. A function only builds a struct if its whole body is one new struct with a variable in each field, such as the constructor that `(->point 1 2)` calls.

`L0818`: Each part of the form must only compute a value too, so `(+ (next! numbers) 1)` is left out.

`L0818`: A call of any other function is left out, because the function can change an argument, print or stop the program. An operator that can stop the program, such as `/`, still counts.

`L0818`: If the program implements the Rust trait of an operator in the template, such as `std::cmp::PartialOrd` for `<`, a call of the operator is left out, whatever the types of its arguments, because it can run that `impl`.

`L0818`: In a program that implements `destructor`, a name, a `fn`, a field read, a new struct, a call of a function that only builds a struct, a case of an enum, an `assoc`, and `first` and `second` of a pair are left out, because a drop of their value can run code. So is an operator whose template can move an argument out, such as `*{0}` or `({0}, 1).1 == 1`.

`L0818`: An `if` and a `match` are left out, because their branches must agree on a type.

`L0818`: A value that a macro wrote together with the body around it is left out. A written value that a macro places in the program counts when each of its copies is dropped, as in `(ignore (+ 1 2))` with a macro `ignore` that expands to `(do (+ 1 2) (do))`.

`L0819`: A `recur` inside a `fn` or another `loop` of the body repeats that one, so it does not count.

`L0819`: A `loop` that a macro outside the prelude wrote is left out.
