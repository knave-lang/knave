# Code module

## The built-ins

The compiler provides the `code` module for macro bodies. Code that uses it exists only at compile time. Importing `code len` hides the runtime `len` in that module, so a call to `len` on a program value there is `L0412`.

| Built-ins | Purpose |
|---|---|
| `first rest list prepend concat len empty? nth take drop` | Build and take apart lists of forms. Data comes first, as in a program: `(take items 2)` and `(drop items 2)`. |
| `symbol? keyword? list? string? number?` | Test what kind of form a value is. |
| `symbol-name`, `keyword-name`, `keyword-field`, `field-keyword`, `keyword-trim-end`, `(symbol context part...)`, `(string part...)` | Read and build names and strings. |
| `escape-string`, `escape-char`, `escape-format`, `string-strip-suffix`, `string-strip-prefix` | Escape a string for a Rust string literal, a Rust character literal or a format string in a template, and drop a suffix or a prefix. `escape-string` and `escape-format` write a control character as a `\u{..}` escape, so `"count\u{1e}"` stays readable. |
| `(string-lines text)`, `(string-trim-start text)`, `(string-trim-end text)`, `(string-length text)`, `(string-drop text count)` | Split a string at each newline into a list of strings, drop its leading or trailing whitespace, count its characters, and drop its first `count` characters. A `count` past the end is an error. |
| `(string-lowercase text)`, `(string-contains? text part)` | Return the text in lowercase, and test whether the text holds `part`. |
| `(same-binding? left right)` | Test whether two symbols refer to the same binding. |
| `(pattern-head? head)` | Test whether the symbol `head` heads a struct or case pattern where it is written: it names a struct type, a case, a name that a failed definer declared, or the short name of a visible case. |
| `(definition-symbol term part...)` | Build a symbol, as `symbol` does, with the scopes of the module that defines the binding `term` refers to. |
| `(type-definition-symbol term part...)` | Build a symbol as `definition-symbol` does, from the type binding `term` refers to, even when `term` also has a value binding. A `term` with no type binding gives a symbol with no scopes. |
| `(definition-call term)` | Return a list that holds the macro call, as written in the source, that defined the module-level binding `term` refers to: the innermost macro call whose written form holds the binding's name. |
| `(type-definition-call term)` | Return a list that holds the macro call, as `definition-call` does, that defined the module-level type binding `term` refers to, even when `term` also has a value binding. A `term` with no type binding, or a type that no macro call defined, such as a kernel `struct`, gives an empty list. |
| `(expand-call call)` | Expand the macro call `call` one step, as Clojure's `macroexpand-1` does, and return a list that holds the expansion. A `call` whose head is not a macro, or whose expansion fails, gives an empty list. The expansion adds no notes, and its only errors are the macro step limit, `L0363`, and a list built past 4,096 levels, `L0325`. |
| `(add-module-note key note)` | Add the form `note` to the notes under the symbol `key` of the module being expanded, and return unit. It changes the expander's state: a note stays only while the macro call that added it succeeds and the expander keeps its expansion, so a note from a failed call or a discarded trial is removed. |
| `(module-notes context key)` | Return the list of notes under the symbol `key`, in the order added, of the module whose scopes the symbol `context` carries exactly, as `definition-symbol` builds it. A `context` with no module's scopes gives an empty list. |
| `(declare-definition name)`, `(declare-macro-definition name)`, `(declare-type-definition name)` | Declare the form `name` as a value name, a macro name, or a type name, that the expansion of the calling macro defines, and return unit. |
| `(project-folders form)` | Return a list of symbols naming each folder of the project that holds the file of `form`. |
| `(form-location form)` | Return a string that holds the location of `form` as `<file>:<line>:<column>`, with the file relative to the root of `use`, such as `"text/format.knv:20:3"`. A form that a macro introduced takes the location of the macro call. |
| `(program-modules)` | Return a list that holds one symbol per module the program loads, other than the prelude's modules, `kernel` and `code`, in the order the modules start loading. Each symbol's name is the module's path, and the symbol carries the module's scopes, as `definition-symbol` builds them, so `module-notes` reads that module's notes. |
| `(module-exports path)` | Return a list that holds a symbol per distinct name that the module at `path` exports, sorted by name, where `path` is a symbol that names the module as `use` writes it. Each symbol carries the module's scopes, so `same-binding?` compares it with a name a program writes. A module that the program has not loaded is `L0204`. |
| `(module-definitions path)` | Return a list that holds a symbol per distinct name that the module at `path` defines, private names included and names that a macro introduces left out, sorted by name. Each symbol carries the module's scopes. |
| `(current-module)` | Return a symbol that names the module being expanded, by its path, and carries that module's scopes, so `module-definitions` and `module-notes` read it. |
| `(module-symbol path)` | Return a symbol that carries the scopes of the module at `path`, where `path` is a symbol that names the module as `use` writes it, so `module-notes` reads that module's notes. |
| `(project-modules)` | Return the symbols of the program's written modules that no library holds, as `(program-modules)` does for every written module, in the same order. `run-tests` calls the tests of these modules only. |
| `(read-form context literal character)` | Read one form from the string literal `literal`, starting at the decoded character `character`. |
| `(located place form)` | Return `form` with the location of the form `place`. |
| `(project-file-name)` | Return the name of the project file, as a string, so a message names the file without restating its extension. |
| `(language-name)` | Return the name of the language, as a string, so `knave doc --write` tags its code fences without restating the name. |
| `(sorted-names names)` | Return one symbol per distinct name in the list `names`, sorted by name. Of the symbols that share a name, the first stays. |
| `(distinct-leading-lines texts)` | Return the strings of the list `texts` in order, without each string that repeats a kept string or a run of its leading lines. A later `"area"` goes when `"area\n    Measures."` was kept. |
| `(closest-name name names)` | Return a list that holds the symbol of `names` closest to `name`, other than `name` itself, ranked as the compiler ranks a misspelled name, or an empty list when none is close. |
| `(fail "message" form)`, `(fail "message" form "help")`, `(fail "message" form "help" description)` | Stop expansion with an error at `form`, an optional help line that says how to fix the call, and an optional description of the error. |
| `(warn "message" form description)`, `(warn "message" form "help" description)` | Report a warning at `form`, with an optional help line, and return unit, so expansion continues. The description names the warning's lint, whose [level](lints.md#rules-and-levels) says how `knave lint` prints it. |
| `number-add number-sub number-lt number-le number-gt number-ge` | Count and compare positions in code. They take integers. |
| `value-eq bool-not` | Compare forms and negate booleans. |

`(definition-symbol term part...)`: An unbound `term` is an unbound-name error at `term`.

`(definition-symbol term part...)`: A kernel form, kernel type or kernel constant gives a symbol with the scopes of `prelude`, the module that documents it.

`(definition-symbol term part...)`: Any other binding that no module defines, such as a local, gives a symbol with no scopes.

`(definition-call term)`: Its symbols carry no scopes.

`(definition-call term)`: A binding that no macro call defined, such as a plain `def`, a local or a kernel form, gives an empty list.

`(definition-call term)`: An unbound `term` is an unbound-name error at `term`.

`(declare-definition name)`, `(declare-macro-definition name)`, `(declare-type-definition name)`: `name` keeps the scopes of the call, as the definition the expansion makes keeps them.

`(declare-definition name)`, `(declare-macro-definition name)`, `(declare-type-definition name)`: When a macro call fails, the expander binds each declared symbol it can bind: every name at module level, and the first value name in a body, so a later use of the name reports no error of its own.

`(project-folders form)`: It holds `tasks` when the file, its links followed, lies under the project's `tasks/` directory.

`(project-folders form)`: Then, by the path the project loaded the file under, as a linked file or inside a linked folder too, it holds `tests` when that path runs through the project's `tests/` directory, and `source` when it runs anywhere else under the project root, `tasks/` included.

`(project-folders form)`: Neither `tests` nor `source` is there for a file loaded from outside the project root or for one outside `tests/` under a folder that holds its own project file, such as a vendored library's, and outside a project the list is empty.

`(project-folders form)`: `deftask` uses it to refuse a task without `tasks`, and `deftest` to warn of a test with `source`.

`(module-symbol path)`: The symbol's name is the module's path.

`(module-symbol path)`: A module that the program has not loaded is `L0204`, and so are `kernel`, `code` and `prelude/internal/code`, which the compiler provides and which hold no notes.

`(read-form context literal character)`: Return a list of the form, with the scopes of the symbol `context` and each span inside `literal`, and the character after it, or an empty list when no form reads there.

`(read-form context literal character)`: Macro expansion keeps those spans.

`(read-form context literal character)`: `(read-form (quote here) "(+ 1 1) tail" 0)` then `=> ((+ 1 1) 7)`.

`(located place form)`: `(located place (quote missing))` then `=> missing`, so an error on the result points at `place`.

`(located place form)`: The macro call that runs `located` keeps that location when it places its output, even when `place` lies outside the call, also through `expand-call`.

`(located place form)`: Any form of the output at that place keeps it too, such as `place` itself returned beside the located form.

`(located place form)`: A later macro call that passes the form on moves it to that call, as with any form from outside it.

Four more compile-time builtins live in `prelude/internal/code`, a compiler-provided module that only the prelude may import, as with every module under `prelude/internal/`.

A `use` of it elsewhere is `L0255`, `code` neither exports nor lists them, and `(use code require-module)` is `L0205`, so no program or library can import them.

A macro that builds a name with the scopes of a prelude module that imports them, through `module-symbol` and `symbol`, still reaches them, and `require-module` then loads only a public prelude module.

`(set-macro-step-limit count)` sets the macro step limit of the enclosing top-level form to `count` and returns `true`, or returns `false` and changes nothing when `count` is not a whole number that fits in 64 bits.

The steps already spent still count, and `with-macro-steps` calls it, failing at the count on `false`.

`(pinned-at place form)` returns `form` with the location of the form `place`, kept when the macro's output is placed at its call even when `place` lies outside that call, and `run-task` uses it to label a task's errors at its `deftask`.

`(require-module path)` loads the public prelude module at `path`, unless the program has loaded it, and returns the symbol that `module-symbol` returns for it, so `(symbol (require-module path) name)` refers to the binding of that name in the module.

`deftask`, `deftest`, `assert` and `run-tests` use it to load their modules only when a program writes them.

Any other path is `L0204`, so a library or a written module never loads through it and every check that `use` makes on a path still holds.

`(introducing-macro form)` returns a list that holds the name of the macro whose expansion introduced `form`, as a symbol with no scopes, or an empty list for a form written in the source, including a form that a macro passes on from its input.

A form that a macro moves to another form's location with `located` or `pinned-at` names no macro either.

`first`, `rest`, `nth`, `take`, `drop`, `len` and `empty?` take constant time: a list that `rest`, `take` or `drop` returns shares its items with the list it reads.

`concat` appends to its first list in place when `list`, `concat` or `prepend` built that list and no other `concat` has grown it since.

Otherwise it copies the first list too.

So a loop that builds a list with `(recur (concat built (list item)) ...)` takes linear time.

`prepend` copies its list.

A keyword is a symbol whose name is `:` followed by at least one character, such as `:year`.

`keyword?` tests for one, and `keyword-name` returns its name without the `:`, so `(keyword-name (quote :year))` is `"year"`.

`keyword-field` returns the field symbol, so `(keyword-field (quote :year))` is `year`, with the keyword's location and hygiene, so an error about the field points at the keyword the user wrote.

`field-keyword` is its inverse: `(field-keyword (quote year))` is `:year`, with the field's location and hygiene.

`keyword-trim-end` drops every `:` that ends a keyword's name, so `(keyword-trim-end (quote :year::))` is `:year`, with the keyword's location and hygiene.

A keyword whose name is only `:` characters, such as `::`, becomes the symbol `:`, which is not a keyword.

The compiler states the `:` marker once, so macro code never compares names with it.

A `fail` error takes the code `L0301` unless its description names another.

The description is a list of `:part value` pairs, as in `(template (:code repeated-parameter :label "given again here" :earlier (unquote first) :earlier-label "first given here"))`.

`:code` names a macro-stage diagnostic by its name in `expand/src/diagnostic/code.rs`, lowercased with `-` for `_`, so a prelude error gets its own code without restating the code list.

A code of another stage is an error, because a code's first digit names the stage that reports it.

`:label "text"` names the label of `form`; a failure with no `:label` labels `form` "here".

`:earlier` marks `form` as a repeat of an earlier form and needs `:earlier-label "text"`, which names the label of that earlier form.

`:note "text"` adds a `note:` line.

`:suggest` names a symbol that replaces `form`, and the help line introduces the replacement, as in `(fail message key "a parameter with a similar name exists" (template (:code unknown-parameter :suggest (unquote closest))))`.

`:once-per definition` marks an error whose cause lies in the macro's definition, so every call that reaches it reports the same error: the expander reports it once, at the first call in source order, among the errors that match it in all but their `in this macro call` labels.

So a marked `fail` in a helper function that several macros call reports once, at the first call in source order of any of them, because the fix lies in the helper.

The REPL checks each input on its own, so it reports a marked error once per input.

`defrule` marks its two template errors this way: a pattern variable at the wrong depth, and a `...` after nothing that repeats.

Leave it out when the error depends on the call, so each call with its own mistake reports its own error.

Any other value is `L0321`.

The message, the help line and the labels are the macro's own words.

A `warn` description takes the parts of a `fail` description, and its `:code` part is required: it names a lint, a diagnostic of the `L08xx` range, by its name in `expand/src/diagnostic/code/lint_codes.rs`, as in `(:code unmatched-link)`.

A description without `:code` is `L0321`, and a name that is not a lint's is `L0322`.

The warning carries the lint's name as its rule, so a filter of lints can match it.

A warning whose form stands for a folder of the project, as in a project rule of `prelude/lint`, cannot take `:label`, `:earlier`, `:earlier-label` or `:suggest`, because a folder has no text to label or edit.

The expansion goes on after the warning, and [only `knave lint`](lints.md#rules-and-levels) prints it.

A warning that a discarded trial reports, such as one inside `expand-call`, goes away with the trial.

A program with an error prints its errors alone.

Macro code that maps a function over a list of forms imports `map-list` with `(use prelude/macros map-list)`, and calls it as `(map-list items function)`.

## The types

`BuiltinSignature` in `expand/src/core/builtin/builtin_signature.rs` states the type of each built-in.

A test checks all macro code of the prelude against these types. The compiler does not check a program's macro code against them. A mistake there is an error when the macro runs.

`form` is the type of every compile-time datum: a symbol, a keyword, a string, a number and a list.

A list of forms is a `form`.

A `form` is copy, so macro code that uses one twice moves nothing.

`never` is the type of `(fail ...)`.

A value of type `never` fits every expected type.

A name for a value of type `never`, or for a function that returns `never`, fits a different type at each use. The name MAY come from a `def`, a `let` or a pattern of a `match`. A parameter of a function keeps one type for the whole body.

An `if` with one `never` branch has the type of the other branch. A `match` with a `never` arm has the type of its other arms, in every order of the arms.

A function that returns `never` fits a function type with any result. An argument of type `never` leaves a type parameter open, so a later argument sets it.

No program can write `form` or `never` as a type. A program can give its own type either name.

`(quote x)` and `(template x)` are `form`s.

A macro takes a `form` and returns a `form`.

In macro code, a string, number or boolean literal is a `form` where a `form` is expected. Elsewhere it has the type that it has in a program.

**A written `true` or `false` is its symbol wherever macro code gives code to a built-in or to the compiler, such as the result of a macro, and a boolean that macro code computes, such as `(empty? form)`, is refused there.**

So `(list true)` gives the list `(true)`. The literal MAY pass through a `let`, an `if` or a function first.

**`value-eq` also compares two booleans while macros run without a type check.** So `(value-eq (empty? form) false)` compares the two values.

Some built-ins take optional arguments or any number of arguments, such as `fail` and `list`. A direct call of one takes the type that fits its arguments. A built-in passed as an argument takes the number of parameters that the call expects. Anywhere else, such as in a `def` or a `local`, a built-in takes only its required arguments.

`bool-not` takes a `bool`. Every other built-in takes only `form`s.
