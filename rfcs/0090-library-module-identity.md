# RFC 0090: A library module is identified by its path and its library

**Status:** Proposed
**Date:** 2026-12-14

## Problem

A module is identified by its path alone. `ModuleRegistry` keys modules by `ModulePath`, and `LibraryTable::owner_of` decides a module's library from the path's first segment. [RFC 0061](0061-project-file.md) gives every module of a library the library's name as its path prefix, and its question 10 adds that "the first segment of a module path picks a library". A library listed by another library takes the same flat prefix, so `keymap`, listed by `hints`, owns the path `keymap` in every program that lists `hints`.

So a program's own `src/keymap.knv` and the library `keymap` would share one identity. The program cannot use the library, because only `hints` lists it (`L0252`), yet its local module of that name is an error. On `main` at `b6822b834`, with `tests/fixtures/libraries/local-keymap`:

```text
error[L0253]: `src/keymap.knv` and library `keymap` share the module path `keymap`
 --> src/main.knv:2:6
  |
2 | (use keymap key)
  |      ^^^^^^ this names both a local module and a library
  |
  = note: library `hints` lists `keymap`, whose modules take the path `keymap`
  = help: rename `src/keymap.knv`
```

The program did nothing wrong. A new `:rev` of `hints` that starts to list `keymap` turns a program that built into one that does not, and the only fix is to rename a file the library never sees. The same holds for a local folder `keymap/`.

The emitted Rust shares the clash. Every module emits at `crate::` plus its path, so the program's `keymap` and the library's `keymap` would both be `mod keymap` at the crate root. `knave emit` on `tests/fixtures/libraries/app` on `main` writes this at the same commit, shown without `shout`'s `assert` and without `mod rt`:

```rust
fn main() {
    crate::rt::restore_default_sigpipe();
    println!("{}", crate::hints::shout("hi"));
    println!("{}", crate::hints::marks::BANG)
}

mod hints {
    pub fn shout(text: &str) -> String {
        format!(
            "{}{}{}",
            text,
            crate::hints::marks::BANG,
            crate::keymap::KEY
        )
    }

    pub(crate) mod marks {
        pub const BANG: &str = "!";
    }
}

mod keymap {
    pub const KEY: &str = "k";
}
```

Messages name a module by its path, so they cannot tell the two apart either. With a typo in `hints`, `main` reports ``module `keymap` does not export `kee` ``, which reads as the program's own `keymap` when the program has one.

This RFC amends what RFC 0061 means by "a library's name as the module path prefix". It settles three things: what identifies a module, where each module emits in Rust, and how a message names each.

## Options

### Question 1: what identifies a module

Only one pair of modules can share a path. A library's own modules take its name as their prefix, so two libraries' modules never share a path, and `L0722` makes a library's name unique in a build. A local module named as a library that the program lists is never loaded: the library takes precedence, and the clash is the warning `L0251`. What remains is a program module and a library that only other libraries list.

| Option | Result |
| --- | --- |
| A, the path and the owning library | A module is identified by its owner and its path. The owner is the library whose files it was loaded from, or none for the program's own modules and the prelude's. The path keeps the library's prefix, so `hints/marks` stays `hints/marks` and the program's `keymap` and the library's `keymap` are two modules with the path `keymap`. `CoreModule::library` already records the owner, and `LoadedTextModules::owners` records it by path |
| B, the path relative to the library, and the library | A library's root module has the empty path, and `hints/marks` becomes `marks` of `hints`. Every place that shows a library module's path, `program-modules`, messages and `module-symbol`, would show a path that no `use` in the program writes |
| C, the path, with a nested prefix | `keymap`, listed by `hints`, takes the path `hints/keymap`. The library's own module `hints/src/keymap.knv` already has that path, so the clash moves into `hints` |

**Recommendation: A.** It changes the key and nothing a user writes. A library's name stays unique in a build, so the owner is the library's name.

`use` resolves as it does today, with one change. In the program, a path whose first segment names a library that only other libraries list loads the program's own module of that path when the file or folder exists, and reports `L0252` when it does not. `L0253` is removed, and no warning replaces it: a warning would still put a library's choice of dependencies in the program's output, and the program could silence it only by renaming its own file. Inside a library, nothing changes.

Each table keyed by a module path today keys by the identity: `ModuleRegistry`, `LoadedTextModules`, `DeclarationKey::InModule` and every other such map. Every name that a user or a macro writes still resolves as a `use` in the module where it is written would resolve it. So `module-exports`, `module-definitions` and `module-symbol` resolve their path from the module being expanded. `knave doc <term>` and the other commands that take a module path resolve it from the program, where `keymap` names the program's module. `program-modules` returns both modules, each as a symbol named `keymap`, and each symbol carries its own module's scopes, so `same-binding?` and `module-notes` tell them apart.

### Question 2: where each module emits in Rust

The prototype below compiled with rustc 1.95.0 and printed `local!k`.

| Option | Emitted path of the library `keymap` | Result |
| --- | --- | --- |
| A, every library under one module | `crate::libraries::keymap` | One rule for every library, listed or not. The program's modules keep `crate::` plus their path. A program module named `libraries` takes `crate::libraries`, and the compiler's module yields, as an item a macro introduced yields today, and takes the next free number, `crate::libraries_2` |
| B, a library at the root, numbered on a clash | `crate::keymap_2` beside the program's `crate::keymap` | Today's Rust when nothing clashes. A library's Rust path changes when the program adds a file, and `keymap_2` does not say which of the two is the library |
| C, the program under one module | `crate::keymap`, with the program's at `crate::program::keymap` | Changes the emitted Rust of every program with a module, to serve programs that use libraries |
| D, a reserved name | `crate::libraries::keymap`, and a program module named `libraries` is an error | Adds a rule to the language that only the emitter needs |

**Recommendation: A.** The Rust shows where each item comes from, a library's path never depends on the program's files, and the program's own Rust does not change. Option A changes the emitted Rust of every program that uses a library. Before 1.0 that needs no migration.

```lisp
;; project.knv
(defproject app (libraries (hints :path "../hints")))
;; src/main.knv
(use hints shout)
(use keymap key)

(defn main () (println (shout key)))
;; src/keymap.knv
(export key)

(def key "local")
;; ../hints/project.knv
(defproject hint-kit (libraries (keymap :path "../keymap")))
;; ../hints/src/lib.knv
(use marks bang)
(use keymap key)

(export shout)

(defn shout (text) (str text bang key))
```

```rust
fn main() {
    println!("{}", crate::libraries::hints::shout(crate::keymap::KEY));
}

mod keymap {
    pub const KEY: &str = "local";
}

mod libraries {
    pub(crate) mod hints {
        pub fn shout(text: &str) -> String {
            format!(
                "{}{}{}",
                text,
                crate::libraries::hints::marks::BANG,
                crate::libraries::keymap::KEY
            )
        }

        pub(crate) mod marks {
            pub const BANG: &str = "!";
        }
    }

    pub(crate) mod keymap {
        pub const KEY: &str = "k";
    }
}
```

A second prototype checked option A's numbering: a program module `libraries` at `crate::libraries` beside `crate::libraries_2::hints` compiled and ran.

The library crate of [RFC 0085](0085-library-build.md) follows the same rule: the project's own modules are the program's, at the crate root, and the libraries it lists emit under `libraries`.

### Question 3: how a message names each

| Option | Program module | Library module | Result |
| --- | --- | --- | --- |
| A, "library module" for a library's | ``module `keymap` `` | ``library module `keymap` `` | Every message that names a library's module says so. A library module's path starts with its library's name, so the two words name the library too |
| B, the library after the path | ``module `keymap` `` | ``module `keymap` of library `keymap` `` | Says the library's name twice |
| C, qualify only on a clash | ``module `keymap` `` | ``library module `keymap` `` when the program also has `keymap`, else ``module `keymap` `` | A message about one module changes when an unrelated file appears. Two rules where one does |
| D, the library's source | ``module `keymap` `` | ``module `keymap` (../keymap) `` | Long, and a `:git` source is a 40-digit commit |

**Recommendation: A.** The typo above reports:

```text
error[L0205]: library module `keymap` does not export `kee`
 --> ../hints/src/lib.knv:2:13
```

The rule covers every message that names a module with its path, such as `L0204`, `L0205`, `L0254` and `L0261`, and the output of a command, such as `knave test`, that names one. A message that already names a library, such as ``library `hints` has no root module `hints` ``, keeps its wording. A doc test is named `<module>/doc:<term>` for the project's own modules only, so a library's module never appears in one.

## Recommendation

Take option A of each question. A module is its owner and its path, and the path keeps the library's prefix. A program module named as a library that only other libraries list is a program module, and `L0253` is removed. Every library module emits under `crate::libraries`, which yields to a program module of that name. A message names a library's module as a "library module".

## Decision

Pending the project owner's decision.

## Rejected options and why

- **A path relative to the library:** a message and `program-modules` would show a path that no `use` writes.
- **A nested prefix:** it moves the clash into the listing library, between its own module and the library it lists.
- **A library at the crate root, numbered on a clash:** a library's Rust path would depend on the program's files.
- **The program under one Rust module:** it changes the Rust of every program to serve the programs that use libraries.
- **A reserved name for the libraries' Rust module:** it adds a language rule that only the emitter needs.
- **A warning in place of `L0253`:** the program could act on it only by renaming its own file.
- **Qualifying a module in a message only on a clash:** one module's message would depend on an unrelated file.

## Rule

On acceptance, RFC 0061's status line records the amendment, and the build changes [docs/language.md: Projects](../docs/language.md#projects), [Modules](../docs/language.md#modules) and [Names in Rust](../docs/language.md#names-in-rust).
