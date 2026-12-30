# RFC 0113: The library root defines what a library makes public

**Status:** Proposed
**Date:** 2026-12-30

## Problem

A program can import every module of a library, and every name that a module exports. An author who writes `(export bracket)` to share `bracket` with the next file also offers it to every other project. The author cannot tell which change breaks a consumer, and `knave build` marks each export `pub`.

The prelude has a rule of its own. A module under `prelude/internal/` is private because of its folder, and no library can do the same.

The project owner decided five points before this RFC. The RFC designs the rest.

| Decision | Choice |
| --- | --- |
| rm-96af | The library root alone defines what is public, with a form of its own. `export` means visible in the project. The design covers the prelude |
| rm-cc9c | The form is called `public` |
| rm-887b | The form can list a whole module, with a marker, as in `(module http/client)` |
| rm-6b5a | A public name whose type is not public is an error. The error does not ship before a type can hide its fields |
| rm-4846 | `knave doc --write` writes pages for the public part only: the root's page and one page for each public module |

A prototype implements the design. It is the local branch `prototype-rm-136d` at `747cb4a76`, and it is never merged. Every message below marked "prototype" is its output, without the final note that names the explanation. [What the prototype shows](#what-the-prototype-shows) lists what it leaves out.

## The example library

The programs below use a library `tags` with three files. This is its root, `src/lib.knv`:

```lisp
(use labels bracket label)

(public (opaque badge) badge-text label make-badge shout
        (module tags/colors))

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
```

`src/labels.knv` has `(export bracket label)`, and `src/colors.knv` has `(export paint)`. This program of another project runs in the prototype:

```lisp
(use tags badge badge-text label make-badge shout)
(use tags/colors paint)

(defn describe ((b badge))
  (badge-text b))

(defn main ()
  (println (label "a"))
  (println (describe (make-badge "b")))
  (println (paint "c"))
  (shout "d"))
```

It prints `label [a]`, `[b]`, `red c` and `[d]`.

## Options

Two questions stay open after the decisions: how a type hides its fields, and how a path in the list is written.

### Hidden fields: a marker in the list

`(opaque badge)` in a `public` or `export` list offers the type without its contents. A bare `badge` offers the type with its fields.

```lisp
(public (opaque badge) badge-text make-badge)
```

```rust
pub struct Badge {
    pub(crate) text: String,
}
```

- One place says what is public, as rm-96af asks. A reader of the list sees which types hide their contents.
- The marker has the shape of `(module path)`, so the list has one kind of exception.
- A bare name keeps the meaning that `export` gives it today, so no `export` of a project changes.
- An author who forgets the marker offers the fields.

### Hidden fields: a marker on the definition

`defstruct` says that its fields are private, wherever the type is exported.

```lisp
(defstruct badge
  :private
  :text string)
```

The emitted Rust is the same as above.

- The definition states the intent once, for every list.
- What is public is then stated in two places, the root and the definition.
- It cannot say that the project's other files read the fields and other projects do not.
- `defstruct` is a prelude macro over the kernel form `struct`, so both forms need a new clause.

### Hidden fields: hidden unless the list opens them

A bare name hides the contents, and a marker shows them.

```lisp
(public badge (open point))
```

- An author who forgets the marker offers less, and adding the marker later breaks no consumer.
- `(export badge)` shows the fields today. Either `export` and `public` read a bare name in opposite ways, or each `export` of a struct in every project changes.

### How other languages hide a type's contents

| Language | Type with its contents | Type alone |
| --- | --- | --- |
| [Haskell](https://www.haskell.org/onlinereport/haskell2010/haskellch5.html) | `T(..)` in the export list | `T`. The report names this as the way to build an abstract type |
| [Elm](https://package.elm-lang.org/help/design-guidelines) | `Type(..)` in `exposing` | `Type`. The package guidelines ask authors to keep tags and record constructors secret |
| [OCaml](https://ocaml.org/manual/moduleexamples.html) | `type t = ...` in the signature | `type t` in the signature, with no representation |

All three decide in the module's list or signature, and none in the definition. In all three the shorter spelling hides the contents.

### Path in the list: as a consumer writes it

`(module http/client)` in the root of `http` names `src/client.knv`. Decision rm-887b shows this spelling.

- The list reads as the consumer's `use` does.
- The root writes the same module as `client` in its own `use`.
- A consumer can list the library under another name. The path in the root starts with the name in the library's own project file. In the prototype, a consumer that lists `tags` as `marks` writes `(use marks/colors paint)`, and it runs.

### Path in the list: as the root writes it

```lisp
(public get (module client))
```

- The root has one spelling for each of its modules.
- The list no longer shows what a consumer writes.

## Recommendation

**Hide fields with a marker in the list, and write the path of a module as a consumer does.** The marker keeps the whole answer in one place and leaves every `export` as it is. The reversed default is safer for an author who forgets, but it gives one bare name two meanings. The path follows rm-887b.

### The form

1. **`public` lists what other projects can import.** Its shape is `(public item ...)`. An item is a name, `(opaque type)` or `(module path)`. A file can hold several `public` forms, as it can hold several `export` forms.
2. **Only the library root can hold `public`.** The root is the file that `:lib` names, `src/lib.knv` by default. A test file, a task file or a program that loads the root changes nothing.
3. **A public name is also exported to the project.** The root needs no second `export` for it. A name that the root only exports is visible in the project alone.
4. **A listed module offers everything that it exports.** `(export (opaque name))` in that module hides the contents of a type.
5. **An unlisted module stays private.** The project's own files import it as today.
6. **Listing a module does not load it.** The compiler checks that its file exists. A consumer pays only for the modules that it imports, and a listed module can use the root's names without a cycle. A check or a build of the library itself loads each listed module.
7. **Judge a `use` by the module that wrote the path.** `L0482` judges a field label the same way. This rule applies it to module paths and to the names after them.
8. **`kernel` and `code` belong to the compiler.** Every module can import them.

`public` is a kernel form. A prelude macro cannot record on a module what another project can import, for the reason that `export` is a kernel form.

### Messages for a `use`

**A private module.** The help names the public spelling when the root offers every name of the `use`.

```lisp
(use tags/labels label)
```

```text
error[L0255]: module `tags/labels` is private to library `tags`
 --> src/main.knv:1:6
  |
1 | (use tags/labels label) (defn main () (println "x"))
  |      ^^^^^^^^^^^ only `tags` can import this module
  |
  = help: `tags` makes `label` public: write `(use tags label)`
```

With `(use tags/labels label bracket)` the help is ``import a name or a module that `tags` makes public: `knave doc "(module tags)"` lists them``. (prototype)

**A name that is not public.** A name that the root only exports gets the same message as a name that the root does not export.

```lisp
(use tags bracket)
```

```text
error[L0205]: library `tags` does not make `bracket` public
 --> src/main.knv:1:11
  |
1 | (use tags bracket) (defn main () (println "x"))
  |           ^^^^^^^ not public
```

(prototype) The build adds the similar-name help that `L0205` has today, taken from the public names only.

**A module that does not exist** stays `L0204`, as in `(use tags/none x)`. A misspelled name of a listed module stays `L0205` with its similar-name help. (prototype) The build drops the advice to edit the `export` list when the module belongs to another project.

**A library whose root file does not exist** has nothing public. Each `use` of one of its modules is `L0262`, which today reports only a `use` of the root itself.

### Messages for `public`

| Mistake | Example | Message |
| --- | --- | --- |
| Outside the root | `(public main)` in `src/main.knv` | `L0267`, below |
| Not defined | `(public nope)` | `L0201`, as `export` gives |
| A name listed twice | `(public label label)` | `L0268`: `` `public` lists `label` twice ``, with a label on each item |
| A module listed twice | `(public (module tags/colors) (module tags/colors))` | `L0268`: `` `public` lists module `tags/colors` twice `` |
| A module with no file | `(public (module tags/none))` | `L0204`: ``cannot find module `tags/none` `` |
| The path of the root's own `use` | `(public (module colors))` | `L0204`, below |
| A module of another library | `(public (module hints/marks))` | `L0204`: `` `hints/marks` is not a module of library `tags` `` |
| An unknown marker | `(public (hidden badge))` | `L0210` with the form's shape |
| `opaque` on a function | `(public (opaque label))` | `L0210`: `` `opaque` takes a struct or an enum: write `label` alone `` |

`L0267` and `L0268` stand for the next free codes. The prototype ran each row.

```text
error[L0267]: `public` belongs in the library root
 --> src/main.knv:1:1
  |
1 | (public main) (defn main () (println "x"))
  | ^^^^^^^^^^^^^ `src/main.knv` is not the library root
  |
  = help: write `export` to share these names with the project's other files, or `public` in `src/lib.knv` to offer them to other projects
```

```text
error[L0204]: `colors` is not a module of library `tags`
 --> src/lib.knv:4:17
  |
4 |         (module colors))
  |                 ^^^^^^ a library makes only its own modules public
  |
  = help: write the path as other projects do: `tags/colors`
```

`export` refuses a name listed twice with `L0268` too. The prelude's own list held `char` and `str` twice, and the prototype found both.

### A path in a macro's template

A public macro can use every module and every name of its own library. The writer of the path decides, and for a template that is the library.

```lisp
(defmacro with-bracket (name)
  (template
    (do (use labels bracket)
        (defn (unquote name) (text) (bracket text)))))
```

A consumer that writes `(use tags with-bracket)` and `(with-bracket wrapped)` runs, although `labels` is private. A path that the consumer passes to a macro stays the consumer's:

```lisp
(use tags import-from)
(import-from tags/labels label)
```

This is `L0255` on `tags/labels`, where `import-from` is a macro of `tags` that expands to a `use` of its argument. (prototype)

Template Haskell gives the same answer. A global name in a quotation becomes its fully qualified name, and a splice can expand to [names that are not in scope at the splice](https://downloads.haskell.org/ghc/9.8.1/docs/users_guide/exts/template_haskell.html). A public macro can therefore refer to a name that its module does not export.

### How `http/client` reads

**In a `use`, position decides.** The first operand is always a module path. The operands after it are always names. In `public`, a bare symbol is a name and `(module path)` is a module.

A library can offer both a name `colors` and a module `tags/colors`. This program imports both, and it runs in the prototype:

```lisp
(use tags colors)
(use tags/colors paint)
```

**In the qualified form of rm-0cac, the text before the last `/` is a module that the file imports.** The form is not built, so no prototype ran these rows. Each row assumes that the module exports the name.

| Imports of the file | Expression | Reads as |
| --- | --- | --- |
| `(use http)` | `http/client` | the name `client` of the root |
| `(use http/client)` | `http/client/get` | the name `get` of the module `http/client` |
| `(use http/client)` | `http/client` | an error: a module is not a value |
| `(use http)`, where `client` is an enum with a case `get` | `http/client/get` | the case `client/get` of the root |
| `(use http)` and `(use http/client)`, with that enum | `http/client/get` | an error that names both readings |

Only the last row has two readings. An error there keeps the rule free of a hidden order. This RFC requires that a listed module is addressed by its full path. rm-0cac decides the rest of the form.

### Hidden contents

A type listed as `(opaque name)` can be named in a signature, stored and passed. Another project cannot use its contents:

- Each field label is judged by the module that wrote it, as `L0482` does today. A macro of the library can read the field in its expansion, and the prototype runs one that does.
- A struct pattern, such as `(badge text)`, names no label. The module that wrote the head of the pattern decides.
- An enum's cases are not imported, and a pattern cannot name them.
- The constructor `->badge` is a name of its own. The root lists it or leaves it out.
- `=`, `prn` and other inferred traits keep working. `prn` of an opaque value prints its contents.

```lisp
(use tags make-badge badge)
(defn main () (println (:text (make-badge "a"))))
```

```text
error[L0482]: the field `:text` of `badge` is private to library `tags`
 --> src/main.knv:2:25
  |
2 | (defn main () (println (:text (make-badge "a"))))
  |                         ^^^^^ `tags` hides the fields of `badge`
  |
  = help: call a function of `tags` that works on `badge`
```

```text
error[L0482]: the fields of `badge` are private to library `tags`
 --> src/main.knv:2:40
  |
2 | (defn main () (match (make-badge "a") ((badge text) (println text))))
  |                                        ^^^^^^^^^^^^ this pattern reads the fields of `badge`
  |
  = help: call a function of `tags` that works on `badge`
```

(prototype) The rule for private fields in one project does not change. A struct now has one of three levels:

| The struct is | Who reads its fields |
| --- | --- |
| in no list, or only in `(export (opaque badge))` | its own module |
| shown in an `export` of the project, and not shown in the public part | the library's modules |
| shown in `public`, or in the `export` of a listed module | everyone |

At the middle level, a label counts as the library's when the module that wrote it is in the library, or when the code that holds it is. Without the second part, a macro of another library that reads a field of an exported struct stops working inside `tags`.

### A public name with a private type

The library's check refuses each public name whose type holds a type or a trait of the same library that is not public.

| Public name | What the check reads |
| --- | --- |
| function | parameters, result and trait bounds |
| value | its type |
| struct with shown fields | field types |
| enum with shown cases | payload types |
| trait | the types of its methods |
| type listed with `opaque`, or a macro | nothing |

A type of another library is that library's to offer, so it is not checked here.

A parameter and a result, when `public` leaves out `(opaque badge)`:

```text
error[L0484]: `badge-text` is public, but the type `badge` is not
 --> src/lib.knv:3:9
  |
3 | (public badge-text label make-badge shout
  |         ^^^^^^^^^^ takes `badge`
  |
  = help: add `badge` to `public`, or `(opaque badge)` to keep its contents hidden

error[L0484]: `make-badge` is public, but the type `badge` is not
 --> src/lib.knv:3:26
  |
3 | (public badge-text label make-badge shout
  |                          ^^^^^^^^^^ returns `badge`
  |
  = help: add `badge` to `public`, or `(opaque badge)` to keep its contents hidden
```

A field, with `(defstruct card :owner badge)` and `(public card shout ...)`:

```text
error[L0484]: `card` is public, but the type `badge` is not
 --> src/lib.knv:3:9
  |
3 | (public card shout
  |         ^^^^ field `:owner` holds `badge`
  |
  = help: add `badge` to `public`, or `(opaque badge)` to keep its contents hidden
```

With `(public (opaque card) shout ...)` the library checks. (prototype) `L0484` stands for the next free code. For a name of a listed module, the help names the `export` list of that module.

### What `knave build` marks `pub`

This replaces "marks each export `pub`" in RFC 0085. A binary crate does not change.

| Item | Rust |
| --- | --- |
| public name of the root | `pub`. A name from another module also gets a `pub use` at the crate root |
| listed module | `pub mod`, with its exports `pub` |
| other module | `mod` |
| exported to the project only | `pub(crate)` |
| field of an opaque struct | `pub(crate)` |

The prototype's crate for `tags`, in part:

```rust
pub use crate::labels::label;

pub struct Badge {
    pub(crate) text: String,
}

pub mod colors {
    pub fn paint<A: std::fmt::Display>(text: &A) -> String {
        format!("red {}", text)
    }
}

mod labels {
    pub(crate) fn bracket<A: std::fmt::Display>(text: &A) -> String {
        format!("[{}]", text)
    }

    pub fn label<A: std::fmt::Display>(text: &A) -> String {
        format!("label {}", bracket(text))
    }
}
```

A Rust program that links the crate calls `tags::label` and `tags::colors::paint`. rustc refuses `tags::labels::bracket` with `E0603` and `make_badge(..).text` with `E0616`.

Rust cannot hide an enum's cases. An opaque enum emits as a `pub enum` with `#[doc(hidden)]` on each case. The prototype emits it without the attribute.

### `module-exports`

The module that wrote the path decides, as for `use`.

| Path, from another project | Result |
| --- | --- |
| the root of a library | its public names |
| a listed module | its exports |
| an unlisted module | `L0255` |
| a module that the program has not loaded | `L0204`, as today |

In the prototype, `(module-exports path)` of `tags` from a consumer gives `badge badge-text label make-badge shout`. It leaves out a name that the root only exports. Inside the library, the root returns every exported name. A symbol from `program-modules` carries the scopes of the module that it names, so `module-exports` of it returns every export, and test runners keep working.

### The prelude

**The prelude follows the same rule.** `prelude/prelude.knv` changes its `export` to `public` and lists each public module, as in `(module prelude/test)`. The modules under `prelude/internal/` are not listed. The folder has no special meaning, and the names that every file gets without a `use` are the root's public names.

The prototype builds the prelude this way, and all programs of the `expand` fixtures give the same result on a prelude that is loaded from its saved state. Four `expand` snapshots change, and only in the wording of `L0255`:

```text
error[L0255]: module `prelude/internal/macros` is private to library `prelude`
```

`knave doc --write prelude` takes its pages from the same list.

### The lint `exported-for-tests`

A name counts as used when it is in the root's `public` list, or when a listed module exports it. A name that the root only exports is judged like a name of any other file. In the prototype, `paint` of `tags/colors` with only a test that uses it gives no warning. It gives `L0812` once the root stops listing the module.

### Documentation

- `knave doc --write` in a project with a library root writes the root's page, with a full section for each public name, and one page for each listed module.
- No page documents a name that is not public. An opaque type's section says that its contents are hidden, and it lists no field and no case.
- `knave doc <name>` still answers for every name of the project.
- A project without a library root keeps one page for each file.

On `knave-commandant` the command fails today with `L0408` in `src/help/prose.knv`. `examples-section` reads `(:examples spec)`, and no struct with that field is loaded when the module is checked alone. The library checks as one program. The build loads the root and the listed modules as one program and writes every page from it, so the failure cannot occur.

### Other designs

- **RFC 0110, module identity (rm-7f1d).** A private module is never a candidate for a clash, so a consumer's `tags/labels` cannot collide with a hidden file. The `lib/` and `project/` prefixes work before a listed module's path. The path inside `public` always means the library itself and takes no prefix.
- **The qualified form (rm-0cac).** [How `http/client` reads](#how-httpclient-reads) states what this RFC requires of it.
- **Linking a program to its library crate (rm-311a).** The project's own program can use what the library only exports, and rustc must then reach it across crates. Rule 7 of the draft makes such an item `pub`. It adds `#[doc(hidden)]` to each item that is `pub` for that reason alone. Knave's rule does not change, because the compiler judges each `use` before it emits.
- **Private fields (rm-6a47, `L0482`).** Hidden contents reuse its writer rule and its code.

### What the prototype shows

**Fixtures and snapshots.**

| Tests | Result |
| --- | --- |
| Every fixture of the light stage tests | 4 snapshots change, all in `expand` |
| 83 `check`, 9 `emit` and 41 `run` fixtures about modules, exports, imports, private fields or libraries, run by name | no snapshot changes |
| 179 tests of `tests/cli/` that name a library, which all pass on `main` | 56 fail |
| The same tests after 14 fixture roots and the roots on 26 lines of test code change `export` to `public` | 19 fail |
| Unit tests of the lint's public names | 1 fails until its root says `public` |

The 56 come from the first run, before the lint changed, and the 19 from the prototype's last commit. Among the 19 are programs that import a private module of a library, builds and lints of roots that still say `export`, two snapshots that hold the commit hash of a fixture library, and three tests of the vendored library that the list below names.

The other `check`, `run` and `emit` fixtures did not run. They need the `Heavy tests` workflow, which needs a pushed branch, and `cargo xtask prepush` refuses the prototype because it grows files past their size limits. The new codes also need 3 explanation pages, and the page for `L0255` changes.

**Instruction counts of `knave check`,** from callgrind on the `local` build profile. Each project is a copy, adapted to compile with this version. "Before" is `main` at `9ac75de3c`. "After" is the prototype at its second commit, `394ea8a00`, with each library root changed to `public`.

| Project | Before | After | Change |
| --- | --- | --- | --- |
| Kogworks | 24,135,245,781 | 24,251,306,970 | +0.48% |
| rmap | 41,732,366,268 | 41,886,927,035 | +0.37% |

**Existing libraries.** `ledelint` and `kogworks` check after one word changes in each root. `knave-commandant` also has to list two types, `arg-match` and `option-match`, that its public `matches` holds. Both fit `opaque`, and Kogworks and rmap then check without another change.

**What the prototype leaves out:**

- It hides contents at the library level only for a library that another project lists.
- It refuses a pattern on an opaque struct only when the root lists the type. An opaque type of a listed module is not covered.
- It checks no enum payload and no trait method for `L0484`, and it reports only the first private type of each public name.
- It gives `L0204` in place of `L0262` for a library without a root file.
- It refuses `public` in a library that stands inside another project's source folder when that project's `knave test` runs the library's tests.
- It does not build the pages of `knave doc --write`.

## Decision

Pending. The project owner answers these questions:

1. **How does a list offer a type without its contents?** (a) `(opaque badge)` in the list, recommended. (b) A marker on the definition. (c) Hidden by default, with `(open point)`.
2. **How does the root write the path of a module?** (a) `(module http/client)`, as rm-887b shows, recommended. (b) `(module client)`, as the root's own `use` writes it.
3. **What does `http/client/get` mean when two imports fit it?** (a) An error that names both, recommended. (b) The longer module path wins.
4. **Is `prn` of an opaque value allowed to print its contents?** (a) Yes, as every inferred trait works today, recommended. (b) No, it prints the type's name alone.

## Rejected options and why

- **A marker on the definition:** it states the public part in two places, and it cannot separate the project's files from other projects.
- **Contents hidden by default:** a bare name would mean one thing in `export` and the opposite in `public`, or every `export` of a struct would change.
- **The path as the root writes it:** the owner's decision shows the consumer's path.
- **Loading each listed module with the root:** each consumer would pay for modules that it does not import, and a listed module that uses the root would be a cycle.
- **Judging a path by the file that holds the expansion:** a public macro could then use only the public part of its own library.
- **A private name reported as unknown:** the author of the program could not tell a spelling mistake from a name that the library keeps.
- **`prelude/internal/` as an exception:** the prototype shows that the prelude needs none.

## Rule

On acceptance, the status lines of [RFC 0061](0061-project-file.md) and [RFC 0085](0085-library-build.md) record the amendments: what a `use` of a library reaches, and what a library crate marks `pub`.

[docs/language/modules.md: Files, imports and exports](../docs/language/modules.md#files-imports-and-exports) and [docs/language/libraries.md: Libraries by path](../docs/language/libraries.md#libraries-by-path) state the rules in force. The build changes both, and it changes `structs.md`, `code-module.md`, `kernel-forms.md`, `lints.md`, `documentation-pages.md` and `emitted-rust.md` in the same folder.
