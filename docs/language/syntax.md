# Syntax

## Source files

The language is named knave. Before [RFC 0062](../../rfcs/0062-rename-to-knave.md), the language was named `rslisp`, with the `.knv` extension. Source files use the `.knv` extension. A source file may start with a UTF-8 byte-order mark, which the compiler skips, as rustc does.

## Forms

The reader knows four rules:

1. A file is a sequence of forms.
2. A form is an atom or a list: `( form* )`.
3. An atom is a string, a number or a symbol.
4. `;` starts a comment that runs to the end of the line.

`(comment form ...)` is the prelude's comment block, as in Clojure.

Its forms must read, so their parentheses balance and their strings close, and `knave fmt` lays them out as code, but they never expand, check or run, so a `defn` inside one defines nothing.

A file keeps scratch expressions in a `comment` to send one at a time to `knave eval` or the prompt.

The call is `unit` at top level and in expression position, as Clojure's is `nil`, so `(+ 1 (comment 2))` is a type error.

There is no `#_` form discard, because it would make `#` a character that the reader treats specially.

## Atoms

| Atom | Examples | Rule |
|---|---|---|
| String | `"hello"`, `"tab\there"` | Double quotes, with Rust's escapes: `\n \r \t \\ \0 \" \u{...}`. |
| Number | `42`, `-7`, `1_000`, `2.5`, `1e9` | A token that starts with a digit, or with `+` or `-` followed by a digit. Such a token must be a valid number. |
| Symbol | `point`, `make-point`, `admin?`, `+`, `...` | Every other token. |

There is no quote shorthand, no `#` syntax and no `[]` or `{}`. The reader rejects `[`, `]`, `{` and `}` so that code from other Lisps fails with a clear message.

A list of source nests at most 1,022 lists deep, a limit that `Form::SOURCE_NESTING_LIMIT` states.

The reader reports a deeper list as `L0108` and skips it, so every later stage recurses only about that deep.

Expansion allows 1,024 lists, a limit that `Form::NESTING_LIMIT` states, two more than source, so macros may nest a source that the reader accepts two lists deeper before the expander reports `L0325`, and a prelude macro such as `when` or `println` adds one.

The compiler runs every command on a fresh stack of `FrontEndStack::SIZE` bytes, four times what a debug build needs at that depth, so a small `ulimit -s` does not limit it, and the test harness runs each fixture worker on the same stack.

Macro output keeps the expansion limit, because a macro can build forms deeper than its source: the expander reports a macro result that nests more than 1,024 lists deep as `L0325` at the macro call, when it turns the result into forms, and it reports an expression nested deeper than 1,024 expressions as `L0325`.

The forms that a top-level `do` splices into a module keep the same limit too: a form spliced through more than 1,024 nested `do` forms reports `L0325`, so a macro that recurses through a top-level `do` stops as it would inside a function.

The macro calls inside one top-level form expand to at most 131,072 forms in all, a limit that `FormBudget::EXPANSION_LIMIT` states.

When an expansion is a call of the kernel `def`, each argument that it returns unchanged as one of its elements counts once, so the prelude `def` spends only the forms it builds.

The expander reports the call that passes it as `L0326`, through `expand-call` and macro value trials too, so a macro whose expansion grows on every step, in one form or across many calls, stops with an error instead of running until it exhausts time or memory.

A list that macro code builds nests at most 4,096 lists deep, four times the limit of a form, a limit that `ListNesting::LIMIT` states, so a macro loop cannot build a value deeper than the compiler can compare or free.

The built-in call that passes it reports `L0325`.

The macro calls in one top-level form run at most 30,000,000 steps, a limit that `StepBudget::DEFAULT_LIMIT` states.

A function call or a `recur` of macro code costs one step for each expression of the body it runs, counted once when the function is lowered.

A macro call through `expand-call` costs 64 steps and one more for each form it returns.

A closure costs one step and one for each binding in scope where it is made, whether or not it uses the binding.

A read of a variable that an enclosing `fn` or `let` binds costs one step for each binding in scope that is newer than its own, and a read of a global or a built-in costs no step.

A built-in costs one step for each list item it copies or reads and one for every 16 bytes of text it reads.

`read-form` and `string-lines` cost three steps for each form they build, the `escape-` built-ins one step for every 16 bytes they build, `add-module-note` one step for every 16 bytes its note holds, and `closest-name` one step for each pair of bytes it compares between the name and the candidates.

The call that passes the limit reports `L0363`, so a macro that loops forever stops with an error.

`(with-macro-steps count form)` sets the limit of its top-level form to `count`, so it raises or lowers it, then expands to `form`.

The limit is set in source only: no file or command-line flag changes it.

Each value that macro code builds is bounded too, whatever its step limit.

A built-in that builds text, such as `string`, `symbol`, `string-lowercase` and the `escape-` built-ins, builds at most 16,777,216 bytes, a limit that `ValueLimits::TEXT_BYTES` states, and `string` and `symbol` stop writing when they reach it.

A built-in that builds a list, such as `list`, `prepend`, `concat`, `string-lines`, `module-notes`, `read-form` and the built-ins that list the program, builds a list of at most 4,194,304 values, a limit that `ValueLimits::LIST_VALUES` states, `string-lines` checks its line count before it splits, and `read-form` counts every form it reads.

A list counts itself and each value it holds, a form inside it counts every form of its tree, up to 524,287, and a list it holds counts at its own size each time it appears, so a list shared through `(list x x)` grows past the limit as fast as a copy would.

The module notes of a program hold at most 268,435,456 bytes in all, counting 64 bytes for each form and the bytes of its text, a limit that `ModuleNotes::BYTE_LIMIT` states, because notes outlive the top-level form that adds them.

The built-in call that passes one of these limits reports `L0355`, and the error passes through `expand-call` and macro value trials as `L0363` does.

Because each step builds at most about 64 bytes of values, the macro calls of one top-level form hold at most about 2 GB at the default limit, and a raised limit raises that bound in proportion.

A `read-form` call that ends in `L0355` reads its whole form before it refuses it, so it can briefly use up to about 2.2 GB more.

That bound is per top-level form: a value that a compile-time `def` keeps lives for the whole program, so each such `def` can hold up to the per-form bound, about 2 GB, and a program of many of them can hold that much for each one.

## Meaning

1. Each kernel form says what each of its positions holds: an expression, a binder, a type, a field label or a module path. The position table of [The forms](kernel-forms.md#the-forms) lists them.
2. A symbol in an expression or type position refers to the binding that its name, namespace and scopes resolve to (see [Hygiene](macros.md#hygiene)).
3. Types and values are separate namespaces, and the position picks one. `str` can name both a type and a macro.
4. In an expression position, a list whose head resolves to a kernel form or a macro is that form. Any other list is a call. In a type position, a list is a type application.
5. A binder is `name` or `(name annotation)`, everywhere a name is bound. For a value the annotation is a type. For a type variable it is the traits the variable implements.

The kernel's names are bindings exported by the built-in `kernel` module.

The prelude re-exports each of them, except the forms that a prelude form replaces: `struct`, `new`, `field`, `assoc-at`, `set-at!`, `map-at`, `enum`, `trait`, `rust-type` and `rust-trait`.

A module that writes one of these forms imports it, as in `(use kernel new struct)`. Without the import, the name is `L0201`.

A call of a prelude macro that expands to one of these forms needs no import, because the macro's template resolves the name in the module that defines the macro.

A user can shadow `if` with `(let (if 3) ...)`, and macros that expand to `if` still get the kernel form.

`()` in an expression is an error. `(do)` is the unit value.
