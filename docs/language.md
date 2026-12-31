# The knave language

These files hold the current rules of the language and of the Rust it emits, for whoever builds the compiler. [The language reference](reference/README.md) is for users of the language.

**Read only the files whose row covers your change.**

## Place a rule

**Write each rule in exactly one file: the first row, from the top, whose "Holds" cell covers the rule.** If another file needs the rule, link to the rule from there.

**If no row covers a rule, add a file and its row.** If a file would pass a limit of `cargo xtask file-sizes`, move one topic of the file to a new file with its own row.

**Write one rule per paragraph or list item.**

## Files

| File | Holds |
| --- | --- |
| [kernel-forms](language/kernel-forms.md) | each kernel form's shape and positions, the kernel's type names, and why the prelude cannot express each one |
| [prelude-names](language/prelude-names.md) | how a prelude name is chosen, and the names that break a rule |
| [body-lints](language/body-lints.md) | what `unused-value` and `loop-without-recur` report |
| [lints](language/lints.md) | `knave lint`, the levels, and what a lint reports |
| [source-formatting](language/source-formatting.md) | `knave fmt` and its layout |
| [tests](language/tests.md) | `deftest`, `assert`, `knave test` and doc tests |
| [tasks](language/tasks.md) | `deftask`, `knave task` and exported tasks |
| [libraries](language/libraries.md) | libraries by path and from git |
| [project-file](language/project-file.md) | the keys, sections and layout of `project.knv` |
| [project-commands](language/project-commands.md) | `knave new`, `upgrade`, `add` and `remove`, how a command finds its project, and builds through Cargo |
| [colors](language/colors.md) | when and how the CLI colors its output |
| [prompt](language/prompt.md) | `knave repl` |
| [eval](language/eval.md) | `knave eval`, its JSON, and the exit code of `knave run` |
| [documentation-pages](language/documentation-pages.md) | `knave doc --write` and `header-shape` |
| [foreign-names](language/foreign-names.md) | `foreign-names`, and how an unknown name matches a name of another language |
| [docstrings](language/docstrings.md) | docstrings, `doc` and its lookups, and `knave doc` |
| [code-module](language/code-module.md) | the built-ins of the `code` module |
| [macros](language/macros.md) | how macros run, `defmacro`, `template`, `defrule` and hygiene |
| [infer](language/infer.md) | the text that `infer` returns |
| [literals](language/literals.md) | the type that a number or string literal takes |
| [type-arguments](language/type-arguments.md) | when a call writes the type argument of a type parameter that only its result names |
| [growing-types](language/growing-types.md) | generic code whose types grow without end, `L0473` |
| [closure-kinds](language/closure-kinds.md) | whether a closure is `Fn`, `FnMut` or `FnOnce`, and the type that a `let` writes for a value that holds one |
| [shared-functions](language/shared-functions.md) | the `fn` type that a `let` gets when `set!`, `push!` or `assoc` puts a second function into it, the `fn` cast in a struct value of two functions, and the shapes that get neither |
| [closure-captures](language/closure-captures.md) | what a returned closure, or one that an opaque value holds, moves, copies or borrows |
| [closure-results](language/closure-results.md) | the form of a `local` closure whose result borrows from its parameters, and the calls it refuses, `L0512` |
| [closure-parameters](language/closure-parameters.md) | how a function-typed parameter is emitted, and the closures it accepts, `L0509`, `L0511` and `L0512` |
| [closure-choices](language/closure-choices.md) | which functions the branches of an `if` or the arms of a `match` can give together, `L0523` |
| [lifetimes](language/lifetimes.md) | the lifetimes in an emitted signature or type |
| [borrows-of-locals](language/borrows-of-locals.md) | which returned borrow of a local or a temporary is `L0510` |
| [loans](language/loans.md) | how long a borrow lasts, and temporaries and `owner` bindings |
| [loans-beneath-references](language/loans-beneath-references.md) | which loans a borrow keeps from behind its reference, and what a reference to a reference lends |
| [lost-borrows](language/lost-borrows.md) | what a value lends after a call or a store that hides which borrow it takes, and the loans of a replaced field |
| [moves-and-updates](language/moves-and-updates.md) | moves, field reads, `set!`, `assoc` and `update` |
| [parameter-modes](language/parameter-modes.md) | whether an unwritten parameter is copied, borrowed, changed or owned, and which types are Copy |
| [dropped-temporaries](language/dropped-temporaries.md) | which temporaries of an argument a closure result keeps, and which the argument drops before the call, `L0520` |
| [arguments](language/arguments.md) | how a call passes each argument, and in which order |
| [adjustment](language/adjustment.md) | the borrow, dereference or copy where a value meets an expected type, and bare slices |
| [text](language/text.md) | how Rust holds each text, the text that a slot refuses, `L0503`, the views of lent text, and the elements of a collection parameter, `L0525` and `L0526` |
| [try](language/try.md) | `try`, `let-try`, `try->` and error conversion |
| [match](language/match.md) | patterns, arms and `let-match` |
| [match-names](language/match-names.md) | a name that a borrow leaves a `match` arm with |
| [matched-temporaries](language/matched-temporaries.md) | which temporaries of a one-arm `match` get an `owner`, and which stay in place |
| [enums](language/enums.md) | `enum`, `defenum`, cases and boxed payloads |
| [structs](language/structs.md) | `defstruct`, constructors, field reads, and the traits that a struct gets |
| [printing](language/printing.md) | printed forms, `show`, `display` and `println` |
| [rust-types](language/rust-types.md) | `deftype`, and `deftrait` with a `rust` clause |
| [traits](language/traits.md) | `deftrait`, `impl`, methods, destructors and trait objects |
| [rust-templates](language/rust-templates.md) | `rust` templates, their clauses, placeholders and `lent` rendering, `L0483` |
| [natives](language/natives.md) | the `(native name)` clause of a prelude template, `L0265`, `L0607` |
| [io-and-time](language/io-and-time.md) | files, standard input, time, and the result of `main` |
| [collections](language/collections.md) | vectors, slices, maps and iterators |
| [standard-types](language/standard-types.md) | the table of the prelude's types and functions |
| [definition-values](language/definition-values.md) | the `def` values that the compiler refuses: one that needs itself, `L0481`, and failing integer arithmetic, `L0480` |
| [modules](language/modules.md) | the passes over a module body, `use` and `export` |
| [functions](language/functions.md) | bodies, `let`, tail calls, `loop` and keyword parameters |
| [emitted-rust](language/emitted-rust.md) | Rust names, panic locations and the layout of the emitted Rust |
| [types](language/types.md) | type syntax, inference, bounds and how a type prints |
| [syntax](language/syntax.md) | what the reader accepts, and what a form means |
