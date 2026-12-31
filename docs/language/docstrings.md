# Docstrings

## Docstrings of definitions

A docstring is a string literal that documents a definition. `defn` and `defmacro` take it as the first body form, provided another form follows it:

```lisp
(defn twice (x) "Doubles a number." (* 2 x))   ; documented
(defn greeting () "hi")                         ; returns "hi", no docstring
(defn pair-of () "a" "b")                       ; documented "a", returns "b"
```

`defstruct`, `defenum`, `deftrait`, `deftype` and `defrule` take the docstring as the first form after their header: `(defstruct point "A point on a grid." :x int :y int)` and `(defrule swap "Swaps the two arguments of a call." rules...)`.

A string in place of the parameter list of `defn` or `defmacro` is `L0328`.

[Bindings](../reference/bindings.md#document-a-definition) states where `def` takes its docstring.

The `def` that programs see is a prelude macro over the kernel `def`, so the kernel form keeps the shape `(def name value)`.

A user documents a definition through these definers.

`(document header text)`, whose `text` must be a string, documents a definition that no definer documents, such as a kernel form or a `def` in a prelude module, or one whose definer's header shows no call shape, such as a `defrule` operator.

A program imports it with `(use prelude/macros document)`.

The header is the term's call form, such as `(document (str part ...) "Builds a string from its parts.")`, or the bare name of a term that takes no arguments, and the page shows it as written.

The header's head names the term, so the name is never written twice.

A head that is not a name is an error.

A user module documents only the terms it defines.

Once every definition of the module is bound, an entry whose head names no definition of the module, such as a kernel form, an imported name or an unbound name, is `L0351`, so an entry may stand above its definition.

`knave eval` checks its entry at its end, on only the `document` entries the entry adds.

The REPL keeps an input that is a lone `document` like a definition input, so the `document` must follow its definition, and a later lone `document` of the same term replaces it.

If the replaced input documents other terms, each term left behind is set aside with one `L0249`.

A lone `document` does not replace a `document` that shares an input with a definition, as in `(do (defn g () 2) (document (g) "A"))`, so that earlier docstring stays.

A definition that collides with an import reports its `L0203` and no `L0351`.

Prelude modules are exempt, because `prelude` documents the kernel.

The prelude documents `str`, `get`, `push!`, `defrule`, `defmacro`, `template` and every export of `prelude/number`, `prelude/logic` and `prelude/function`.

It also documents each export that no `defmacro` or `defn` defines this way of `prelude/text`, `prelude/io`, `prelude/vec`, `prelude/iterator`, `prelude/sequence`, `prelude/option`, `prelude/result`, `prelude/types`, `prelude/pair`, `prelude/ownership`, `prelude/map` and `prelude/syntax`.

The prelude's string lookups, `docstring`, `doc-header`, `doc-body` and `doc-page`, expand to string literals at expansion time, so `(def twice-doc (docstring twice))` emits `const TWICE_DOC: &str = "Doubles a number.";`, and a program's emitted Rust is the same with and without its docstrings:

| Lookup | Returns |
| --- | --- |
| `(docstring term)` | The docstring. |
| `(doc-header term)` | The first line of the definition as written, such as `"(defn twice (x))"`, or the bare name of a term without a written header. |
| `(doc-body term)` | The page after its header: a blank line, then the docstring, or `No documentation.` for a term without a docstring. |
| `(doc-page term)` | The page: the text of `(doc-header term)` followed by the text of `(doc-body term)`. |

`(doc term)` prints the page to standard output, as `knave doc` prints it, and returns `unit`: it expands to `(println (doc-page term))`, so `(doc twice)` at the prompt prints the page as text, and `(def p (doc twice))` binds `unit` and prints the page when a form first reads `p`. Write `(doc-page term)` to keep the page as a string.

A lookup finds the docstring in the module that defines the binding `term` refers to, so an imported or re-exported term needs no other export.

Each definer stores the docstring of a documented definition as a note under a key of its term in its module's notes, with `add-module-note`, and lists the term under `documented-terms-key`.

`noted-term` reads the term a note documents.

The compiler reads the keys and `noted-term` from `prelude/internal/macros`, the module that defines the `docstrings-key` that `prelude/macros` exports.

A user's macro may add the note under `docstrings-key` with `add-module-note` instead: a lookup that finds no note under the term's key reads the module's notes under `docstrings-key`, and `find-doc` reads both once per module.

A definer defines no other name, so a program may define `doc/twice` beside a documented `twice`.

An undocumented definition stores nothing.

A lookup reads the notes of the defining module with `module-notes` and takes the note whose name refers to the same binding as `term`, so a documented name that a macro introduces never answers for a user's name of the same spelling.

A lookup reads the docstring of the type binding only when the value binding has none, so a documented struct keeps its page beside an undocumented function of the same name.

Every bound term has a page, as in `go doc`.

A term without a docstring gets its header, a blank line, then `No documentation.`.

The lookup rebuilds the header of every page from the macro call that defined the term, which `definition-call` returns, or `type-definition-call` for a documented struct.

The header is as many leading forms of the call as the shape that the call's macro states with `header-shape` (see [Header shapes](documentation-pages.md#header-shapes)), or the whole call when the call is shorter than the shape, so `(doc-page twice)` after `(defn twice (x) (* 2 x))` is `"(defn twice (x))\n\nNo documentation."`.

A lookup reads the shapes of the module that defines the definer only, so a user definer states its shape in its own module.

When the call's macro states no shape, the lookup expands the call one step with `expand-call` and tries the expansion's macro, until a macro states a shape, for at most 32 expansions.

A definition made through a user macro thus shows the same header with or without a docstring:

```lisp
(defrule my-defn ((n p b ...) (defn n p b ...)))
(my-defn twice (x) (* 2 x))
(def twice-page (doc-page twice))   ; "(defn twice (x))\n\nNo documentation."
```

With `(header-shape (my-defn name parameters))`, the same page starts with `(my-defn twice (x))`.

The walk ends with the term's bare name after 32 expansions, at a call whose expansion fails, or at an expansion that is not a list headed by a bound macro's symbol, such as a call of an unbound name.

When an expansion is a `do`, the walk continues from the first of its forms, in order and through a nested `do`, whose header has the term, or a list headed by the term, right after the head, so when `(defpair left right)` expands to `(do (defn left (x) x) (defn right (y z) y))`, the page of `right` starts with `(defn right (y z))`.

When no form's header has the term there, the walk takes the first header that holds the term as a name at any later place, as when a macro's `do` forwards both names to a call of a shaped `defpair`, and otherwise the page takes the bare name.

A plain `def` is a call of the prelude `def`, whose shape is `(def name)`, so `(doc-page limit)` after `(def limit 10)` is `"(def limit)\n\nNo documentation."`, and so is the page of a `def` that a user macro writes.

A term that no macro call defined, such as a parameter, takes its bare name as header.

`prelude/prelude.knv` documents each kernel form, each kernel constant and each kernel type except `fn`, `ref`, `mut`, `char` and `str` with `document`, beside the kernel's header shapes, and a lookup of a kernel name reads the notes of `prelude`, the module that exports the kernel, so `(doc-page if)` starts with `(if test then else)`.

A kernel type with no form row has its shape as header, as `(with type type)`, or its bare name, as `int`, and a constant's header is its name.

The page of `fn`, `ref` or `mut` is the page of the kernel form of that name.

The page of `char` or `str` is the page of the prelude value of that name.

An unbound term is `L0201`, with the closest name.

`(docstring term)` of a term without a docstring is `L0327`.

`(dir)` prints the names the current module defines, private names included, and `(dir module)` prints the names the module at `module` exports, on one line in name order. A module without names prints `No names.`. Written in the module's own body, `(dir module)` lists no exports, as a module lookup does.

`(apropos text)` prints the names that hold `text`, ignoring case, on one line in name order.

`(find-doc text)` prints an entry per term whose name or docstring holds `text`, with the entries of a module page: the names that hold it first, then the terms whose docstring alone holds it.

`text` is a symbol, or a string when it holds spaces.

A search covers each module the program loads, private names included, and what `prelude` exports.

A search in a library's body misses the modules that load after it, such as the module that imports it.

A `find-doc` with no match prints `No matches.`, an `apropos` with no match also points to `find-doc`, and neither is an error.

Each of these forms is also a lookup: `(doc-page (apropos sort))` starts with the form as written, then a blank line, then the results, and `knave doc '(apropos sort)'` prints it. `(docstring (dir))` is `L0327`.

A docstring is Markdown. A lookup removes the indentation that every written continuation line shares, as Python's `inspect.cleandoc` does, except on a line that continues a string in docstring code, an example paragraph or a `knave` fence, which keeps its text as `knave test` reads it, and drops blank lines at both ends. Write docstrings to these rules, which no compile error enforces:

- The first line is one complete summary sentence.
- Lines stay within 80 columns.
- Continuation lines are indented to the body.
- Markdown conventions apply.

`knave doc [--types] [--file <entry>] <term>` prints the page that `(doc-page <term>)` returns, for a prelude term or, with `--file`, for a term the entry module defines or imports.

`<term>` is one form, so `knave doc --file main.knv '(module geometry)'` prints a module's page.

A term that starts with `--` reads as a flag, so it goes after the end-of-options separator: `knave doc --file main.knv -- --verbose`.

An unknown flag in place of the term is exit 2, and its error names that form.

It expands `(doc-header <term>)` and `(doc-body <term>)` and prints the first followed by the second, so it can color the header apart from the docstring, as [Colors](colors.md) states.

**`knave doc <code>` prints the explanation of a diagnostic code, such as `knave doc L0501`.**

A term spelled as a code of `crates/expand/src/diagnostic/code.rs` or of a file of `crates/expand/src/diagnostic/code/` names that code before any binding does, and any other term, such as `L0999`, is looked up as a term.

The page is a header of the code and its name in words, as in `L0501: use after move`, a blank line, then the explanation, with exit 0.

Every code of the table has an explanation, and a test checks it, so a new code brings its explanation in the same pull request.

Every diagnostic whose code is in the table, warnings included, ends with `= note: run `knave doc <code>` for an explanation`.

An explanation lives where the diagnostic's wording lives.

For a code that the compiler reports, it is a Markdown file `crates/expand/src/diagnostic/explanations/<code>.md` that the compiler embeds.

For a lint that the prelude reports, it is the docstring of the first definition of a public prelude module that takes the lint's name, as `(lint-explanation name paths)` of `prelude/documentation` finds it, with each untagged fence tagged `knave`, so the explanation of `L0801` is the docstring of `unused-binding` in `prelude/lint`.

An explanation says what the error means without restating the diagnostic's wording, then holds a `## Erroneous example` section and a `## Fixes` section of `knave` blocks, which a docstring writes as untagged fences.

A test checks that each erroneous example reports the code as its first error and that each fix checks without errors.

A code that no example the tests can run reaches, such as `L0108`, which needs a list nested 1,023 deep, or `L0254`, which needs a git checkout, holds a `## Described example` section in place of `## Erroneous example`, which the tests do not run.

A `knave` block there fails a test, so every `knave` block of an explanation runs, and an explanation that holds both headings or neither fails a test too.

**`knave doc <name>` prints the page of a lint rule of `prelude/lint`, such as `knave doc unused-binding`, when the name has no binding where the term is looked up, and so does `knave doc --types <name>`, with no type line.**

`(rule-page-part part name)` of `prelude/documentation` reads the rules from `rule-names` and `project-rule-names` of `prelude/lint`, so a name that the program binds keeps its own page, and the name of a lint that the compiler reports, such as `unreachable-arm`, is looked up as a term.

**`knave doc <name>` prints the page of a kernel form that the prelude does not re-export, such as `knave doc new`, when the name has no binding where the term is looked up.**

Under the header, that page says ``Needs `(use kernel new)`.``, and `knave doc --types <name>` prints it with no type line.

`(kernel-page-part part name)` of `prelude/documentation` finds the name in the exports of `kernel`.

With `--file`, a module that imports the form gets the page without that line, and a name that the module binds keeps its own page.

`(doc new)` and `(doc-page new)`, in a program and at the prompt, look up only a name that the module binds, so they report `L0201` until the module imports `new`.

`--types` also type checks the program and prints the inferred type of the definition that the page describes above the page, as the line that `knave types` prints: `--types twice` prints `(type twice (fn (int) int))`, a blank line, then the page.

A macro that answers for a function, such as `->point` or a `defn` with keyword parameters, gets that function's type under the macro's name.

A term with no type of its own, such as a struct, another macro or a kernel form, gets the page alone.

A documented struct `point` beside an undocumented function `point` gets the struct's page, so it gets no type line.

When the program does not type check, `--types` prints the page with no type line, the errors on stderr, and exits 1.

`(doc term)` and `(doc-page term)` never show a type, because a lookup expands before the type checker runs.

## Module docstrings

A module docstring documents a whole file.

Write it with the prelude definer `module`, as in `(module "Shapes on a grid.")`, which follows the rules of every docstring and emits nothing.

It stores its text under `module-docstrings` in its module's notes, so a module without one stores nothing, and no `document` call can write it.

If a file has several, the first wins.

A `module` whose argument is not a string is `L0301`.

`(module path)` in place of a term looks up the module at `path`, written as `use` writes it, in `doc`, `doc-page`, `doc-body`, `docstring` and `doc-header`.

A bare name always means its binding, so `(doc geometry)` shows the page of a binding named `geometry`, and `(doc (module geometry))` shows the page of the module.

The module must be loaded: the entry module, a module the program imports, or a module of the prelude that the prelude itself loads.

Any other path is `L0204`.

Any other form in place of a term is `L0301`, reported at that form.

The header of a module is `(module path)`. Its page is the header, a blank line, the docstring or `No documentation.`, then, when the module exports a name, a blank line and one entry per exported name, in name order:

```text
(module geometry)

Shapes on a grid.

(defn area (width height))
    Multiplies two sides.
(defn perimeter (width height))
```

An entry is the name's header, then, for a name with a summary, the first line of its docstring indented four spaces.

A re-exported name shows the header and the docstring of the module that defines it.

Names with one header and one docstring share one entry, the entry of the last name in name order.

A name without a docstring also joins the entry of a later name with the same header, so a struct exported as `->point` and `point` lists its `defstruct` header once, with the struct's summary.

A blank module docstring counts as none.

`(docstring (module path))` of a module without a docstring is `L0327`.

A module's `export` lists expand after its `def` values, because exporting a trait needs the trait's methods. So a lookup of a module written in that module's own body lists no exports. `knave doc` looks up after the entry module has expanded, so `knave doc --file main.knv '(module main)'` lists them.
