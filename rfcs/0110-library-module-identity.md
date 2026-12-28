# RFC 0110: A project module and a library module may share a path

**Status:** Proposed
**Date:** 2026-12-28

This RFC replaces the draft that decision `rm-7e57` sent back, which had the number 0090. It follows that decision and `rm-58df`, and amends what [RFC 0061](0061-project-file.md) means by a library's name as the module path prefix.

## Problem

A module is identified by its path alone, and a library's modules take the library's name as the first part of their path. The prelude's modules have paths under `prelude/` in the same way. So a file of the project and a module of a library can want the same path, and only one of them can have it. Today the answer depends on which library it is. On `main` at `634ad7de7`:

| The project has | and | `main` does this |
| --- | --- | --- |
| `src/hints.knv` | lists a library `hints` | A `use` loads the library, with the warning `L0251` |
| `src/keymap.knv` | lists `hints`, which lists a library `keymap` | A `use` is the error `L0253`, though the project cannot use the library |
| `src/prelude/logic.knv` | the prelude has `prelude/logic` | A `use` loads the prelude's module in silence, and `L0205` says that `prelude/logic` does not export `label`, though the project's file does |
| `src/prelude/hints.knv` | the prelude has no such module | A `use` loads the file without the implicit prelude import, so `defn` in it is `L0201` |

In the second row, a new `:rev` of `hints` that starts to list `keymap` breaks a project that did nothing wrong. The only fix in every row is to rename a file.

## Options

The owner settled the main rule in `rm-7e57` and `rm-58df`. The [rule](#the-settled-rule) comes first, then the questions that it leaves open.

### The settled rule

**A module is identified by its owner and its path.** The owner is the library that holds the file, or the project itself. The path of a library's module keeps the library's name as its first part, so `marks` of `hints` stays `hints/marks`. The project's `hints` and the library's `hints` are two modules with the path `hints`. Two libraries never share a path, because `L0722` keeps a library's name unique in a build.

**A bare `use` loads whichever module has the path.** The candidates are the module of the project and the module of a library, and a candidate counts only when its file exists and the `use` is allowed to name it:

| Candidates | `(use hints shout)` |
| --- | --- |
| The project's module only | Loads it |
| The library's module only | Loads it |
| Both | The ambiguity error |
| None | The error of today, such as `L0204`, `L0252` or `L0262` |

The clash is on the whole path, not on its first part. A project that lists `hints` may have `src/hints/extra.knv`, and `(use hints/extra tip)` loads it as long as the library has no module `extra`.

A module that the `use` is not allowed to name is no candidate. So a library that only another library lists never clashes with a project's module, and neither does a module under `prelude/internal/`. Without a project module of that path, they stay `L0252` and `L0255`. A module that a library keeps private under decision `rm-96af` is no candidate for another project either.

**A prefix picks one of the two.** `project/hints` is the module `hints` of the project, and `lib/hints` is the module `hints` of the library `hints`. The prefix is never needed without a clash, and is allowed there. It is not part of the module's path: `hints` and `project/hints` load one module, and that is no `L0261`.

```lisp
;; project.knv
(defproject app (libraries (hints :path "libs/hints")))
;; src/main.knv
(use lib/hints shout)
(use project/hints tip)

(defn main () (println (shout tip)))
;; src/hints.knv
(export tip)

(def tip "rest")
;; libs/hints/project.knv
(defproject hints)
;; libs/hints/src/lib.knv
(export shout)

(defn shout (text) (str text "!"))
```

**The ambiguity error names both modules and both fixes.** With `(use hints shout)` in that program:

```text
error[L0266]: `hints` names two modules
 --> src/main.knv:1:6
  |
1 | (use hints shout)
  |      ^^^^^ a module of this project and a library module
  |
  = note: module `hints` is `src/hints.knv`
  = note: library module `hints` is `libs/hints/src/lib.knv`
  = help: to load module `hints`, write `project/hints`
  = help: to load library module `hints`, write `lib/hints`
  = note: run `knave doc L0266` for an explanation
```

It is one new code, the next free one in its range when the build lands. `L0251` and `L0253` are removed. Each ambiguous `use` reports it, and it binds the listed names as `L0204` does, so nothing else fails because of it. A file that no `use` names reports nothing.

**The prelude is a library.** A file under `src/prelude/` is an ordinary module of the project, with the implicit prelude import. `(use prelude/hints label)` loads it when the prelude has no `prelude/hints`. When both have the module, the bare `use` is the same error, and the note for the prelude's module reads ``library module `prelude/logic` is the language's own``. The fixes are `project/prelude/logic` and `lib/prelude/logic`. The implicit import and every `use` inside the prelude's own modules load the language's files and look at no file of the project.

**`project`, `lib` and `prelude` are reserved library names.** `L0720` refuses them, as it refuses `project` and `prelude` today. `lib` is new. So `lib/prelude/...` always means the language's library.

The rule has two costs:

- A release that adds a module can make a bare `use` ambiguous until the user adds a prefix. This holds for a new Knave, which can add a prelude module, and for a new `:rev` of a library.
- A path does not say by itself whose module it is. `(use prelude/hints label)` can name a file of the project, and so can `(use hints/extra tip)`.

### Question 1: what `lib/x` means when the project has a folder `src/lib/`

Only library names are reserved, so a project may have folders named `lib` and `project`. On `main`, `(use lib/shapes area)` loads `src/lib/shapes.knv`.

| Option | Result |
| --- | --- |
| A, the prefix always wins | A path that starts with `lib/` or `project/` is a prefixed path, whatever files exist. The folder's module is `(use project/lib/shapes area)` |
| B, the folder is one more candidate | `lib/shapes` loads the folder's module when no library `shapes` exists, and is ambiguous otherwise. A project with `src/shapes.knv`, `src/lib/shapes.knv` and a library `shapes` has no way to write the library's module, and `src/lib/prelude/logic.knv` means that `lib/prelude/logic` is not always the language's |
| C, refuse the folders | A project may not have `src/lib/` or `src/project/`. The owner rejected refusing a folder name in `rm-58df` |

**Recommendation: A.** The reader knows what a prefix means without looking at the files, and there is always a spelling for each module. This is the one case where a path needs a prefix without two modules of one path. When a prefixed path finds nothing and the folder has the file, the error shows the longer path:

```text
error[L0204]: cannot find library module `shapes`
 --> src/main.knv:1:6
  |
1 | (use lib/shapes area)
  |      ^^^^^^^^^^ this project lists no library `shapes`
  |
  = help: to load `src/lib/shapes.knv`, write `project/lib/shapes`
```

A prefix needs a part after it. `(use lib label)` still loads `src/lib.knv`, the default library root, as a test of a library does today. `(use project)` stays `L0250`, and so does `(use project/project)`.

### Question 2: whether the rule holds inside a library

On `main`, a `use` in a library's file loads a listed library over the library's own file of that name, with no message.

| Option | Result |
| --- | --- |
| A, every project follows the rule | In a file of `hints`, `project/` means `hints` itself, and an ambiguous `use` is the error. A file means the same whether its project is the program or a library of another one |
| B, only the program's project | A library's clash stays silent when another project uses the library. The library's own `knave check` reports an error that its users never see |

**Recommendation: A.** A library's author sees the error first, because `knave check` in the library reports it. The cost is that a new Knave that adds a prelude module can break a library that has a file of that path, and the program's author then waits for a new `:rev` of the library.

### Question 3: whose modules a macro's path names

A macro of `hints` can expand to `(use labels label)`, where `labels` is a module of `hints`. On `main`, that path is read in the module that calls the macro. The program below prints `program` when it has a `src/labels.knv`, and is `L0204` without that file. The library's own `labels` is never loaded:

```lisp
;; libs/hints/src/lib.knv
(export with-label)

(defmacro with-label (name)
  (template (do (use labels label)
                (defn (unquote name) () label))))
;; src/main.knv
(use hints with-label)

(with-label show)

(defn main () (println (show)))
```

| Option | Result |
| --- | --- |
| A, the project that wrote the path | The path is read in the project of the module whose scopes its symbol carries, as hygiene reads every other name. `labels` is the library's, and `project/labels` in the template is too. A path that the caller passes to the macro is the caller's |
| B, the project that calls the macro | As today. A file that the program adds under `src/prelude/` can make a library's macro ambiguous, at a call that the program cannot fix |

**Recommendation: A.** Without it, `project/` in a template would name a different project at each call. It is also the rule that decision `rm-6a47` sets for private fields.

### Question 4: `kernel` and `code`

`kernel` and `code` are modules of the language, and already reserved library names. `src/kernel.knv` is ignored in silence today.

| Option | Result |
| --- | --- |
| A, the same rule | `src/kernel.knv` is an ordinary module. `(use kernel label)` is ambiguous beside it, and `project/kernel` and `lib/kernel` are the fixes |
| B, as today | The file is ignored, and `(use kernel label)` reports that `kernel` does not export `label` |

**Recommendation: A.** `rm-58df` names only the prelude, but an exception for two more names would need its own explanation.

### Question 5: files that a command reads as modules

`knave test`, `knave task`, `knave check` and `knave doc --write` read whole folders. A file there with a library's path is `L0258`, and one with a path of the language is `L0257`, because the other module would load in its place.

**Recommendation: remove both errors.** Their reason goes away. The entry that the command writes names each file with `project/`, so `tests/hints.knv` and `src/prelude/hints.knv` load as the project's modules. To keep them would refuse a file name that `rm-58df` allows. A file named `project.knv` stays `L0250`.

`L0256`, for a file in `tests/` that hides one in `src/`, stays: both are modules of the project.

### Question 6: where each module emits in Rust

| Option | The library's `hints` | Result |
| --- | --- | --- |
| A, every library under one module | `crate::libraries::hints` | One rule for every library, the prelude included. A project's module is `crate::` plus its path |
| B, a number on a clash | `crate::hints_2` beside the project's `crate::hints` | A library's Rust path changes when the project adds a file |
| C, the project under one module | `crate::hints`, with the project's at `crate::project::hints` | Changes the Rust of every program with a module |
| D, only the prelude stays at the root | `crate::libraries::hints`, and `crate::prelude::iterator` | Shorter paths, but the project's `src/prelude/` meets the language's `mod prelude`, which needs a second rule |

**Recommendation: A.** The Rust shows where each item comes from, and nothing the project adds moves a library. `libraries` joins `rt` in the rule that `ModuleName` has today: a written module of that name takes a trailing underscore, so the project's `libraries` is `crate::libraries_`. The program with `lib/hints` and `project/hints` above emits:

```rust
fn main() {
    println!("{}", crate::libraries::hints::shout(crate::hints::TIP))
}

mod hints {
    pub const TIP: &str = "rest";
}

mod libraries {
    pub(crate) mod hints {
        pub fn shout(text: &str) -> String {
            format!("{}!", text)
        }
    }
}
```

A call of a prelude function that emits as a function becomes `crate::libraries::prelude::iterator::sum(...)`. This changes the Rust of every program that reaches one or that uses a library. The library crate of [RFC 0085](0085-library-build.md) follows the same rule: its own modules are at the crate root, and the libraries it lists are under `libraries`.

### Question 7: how a message names each module

| Option | Project module | Library module |
| --- | --- | --- |
| A, two words for a library's | ``module `hints` `` | ``library module `hints` `` |
| B, the library after the path | ``module `hints` `` | ``module `hints` of library `hints` `` |
| C, A only on a clash | ``module `hints` `` | ``library module `hints` ``, or ``module `hints` `` when the project has no `hints` |

**Recommendation: A.** The first part of the path already names the library, so B says it twice, and in C a message changes when an unrelated file appears. Every message that names a module by its path follows it, such as `L0204`, `L0205`, `L0206` and `L0254`. The prelude's modules are library modules, so ``library module `prelude/logic` does not export `label` ``.

A type name that carries its module's path, as in `map/point`, takes the prefix only when the paths of two such types in one message are equal: `project/hints/point` and `lib/hints/point`.

### What follows from the rule

- **Macro code.** `module-exports`, `module-definitions` and `module-symbol` read a path as a `use` in the same place would, prefixes included, and an ambiguous path is the same error. A symbol that `program-modules`, `project-modules`, `current-module` or `module-symbol` returned names its own module, because it carries that module's scopes. `program-modules` returns both modules of one path. `require-module` loads the prelude's module.
- **Commands.** A module that a command takes, as `knave test --untested hints` or `knave doc "(module hints)"`, reads as a `use` in the program.
- **Docstrings.** A link such as `[hints/shout]` reads its module path in the same way. A link that is ambiguous is the warning `L0802`, whose help shows the two prefixed links.
- **Tools.** `knave fmt` keeps a prefix as written, and no lint reports a prefix that is not needed.
- **An entry under `src/prelude/`.** For an entry `src/prelude/text.knv`, `(use prelude/text ...)` is the ambiguity error. Ruling `rm-49b3`, which loads the language's module there, held until this rule.
- **The two prefixes and `rm-0cac`.** One file can use `lib/hints` and `project/hints`. If both export one name, importing it twice stays `L0203`, which `(use module)` of `rm-0cac` can solve.

### Prototype

A prototype in the compiler, not committed, read the candidates and the prefixes for a `use` in the program. It gave these results:

| Program | Result |
| --- | --- |
| Bare `hints`, in the project and in a listed library | The ambiguity error, with the text above and the code of `L0253` |
| `lib/hints` and `project/hints` in one file | Runs, and prints `rest!` |
| `src/hints/extra.knv` beside a library `hints` with no `extra` | Both bare uses load |
| `src/keymap.knv` beside a library that only `hints` lists | Each file gets its own `keymap` |
| `src/prelude/hints.knv` | Loads with the prelude's names |
| Bare `prelude/logic` in both | The ambiguity error |
| `project/prelude/logic` and `lib/prelude/logic` in one file | Runs, with a name from each |
| `src/prelude/logic.knv` that nothing uses | Runs, and the prelude's `not` still works |
| `src/kernel.knv` | The ambiguity error, and `project/kernel` with `lib/kernel` runs |

The prototype did not cover Questions 2, 3 and 5, the wording of Question 7 or the error of Question 1. A Rust file written by hand in the shape of Question 6 compiled with rustc 1.95.0 with warnings denied, and `rustfmt --check` passed. It held a project's `hints`, `prelude/logic` and `libraries` beside a library's `hints` and the prelude.

## Recommendation

Take the settled rule, with option A in each question that has options, and remove `L0251`, `L0253`, `L0257` and `L0258`. The project and its libraries, the prelude included, then follow one rule: a bare path loads the only module that has it, two are an error, and a prefix picks one.

## Decision

Pending the project owner's decision on the questions above. The owner decided the settled rule in `rm-7e57` on 2026-12-21 and extended it to the prelude in `rm-58df` on 2026-12-22.

## Rejected options and why

- **The library wins, with a warning:** the project's file is ignored, and the only fix is a rename.
- **The project wins:** a file that the project adds changes what other files import, in silence.
- **A prefix on every library `use`:** the owner rejects a longer spelling where nothing is ambiguous.
- **Refuse a file under `src/prelude/`:** the owner finds it wrong to refuse a folder name in a project.
- **A clash on the first part of the path:** `src/hints/extra.knv` would need a prefix though no library has that module.
- **A folder `src/lib/` as one more candidate:** some modules would have no spelling.
- **A path relative to the library, such as `marks` of `hints`:** messages would show a path that no `use` writes.
- **A library at the crate root, numbered on a clash:** its Rust path would depend on the project's files.

## Rule

[docs/language/libraries.md](../docs/language/libraries.md) and [docs/language/modules.md](../docs/language/modules.md) state the rules in force. On acceptance, RFC 0061's status line records the amendment. The build changes those two files, and also `tests.md`, `tasks.md`, `documentation-pages.md`, `code-module.md`, `lints.md` and `emitted-rust.md` in the same folder.
