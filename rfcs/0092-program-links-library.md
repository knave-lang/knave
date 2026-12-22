# RFC 0092: A project's program links to its library crate

**Status:** Proposed
**Date:** 2026-12-22

## Problem

In a project with both an entry and a library root, `knave build` builds the entry's binary, then the library root as a library crate ([RFC 0085](0085-library-build.md), rule 6). The binary holds its own copy of each library function it uses, so rustc compiles that function twice, and nothing uses the rlib. The project owner deferred a program that links its library crate, as Cargo's does, to this RFC (D146).

The two crates cannot be linked as they are, because each comes from its own type check, and a function's Rust signature depends on its uses:

```lisp
;; src/lib.knv
(export double port keep)

(defn double (n) (* n 2))
(defn port () 8080)
(defn keep (item) item)
;; src/main.knv
(use lib double port keep)

(type listen (fn (u16) unit))
(defn listen (p) (println p))

(defn main ()
  (println (double (the u8 4)))
  (println (keep "x"))
  (listen (port)))
```

| Function | In the binary | In the library crate |
| --- | --- | --- |
| `double` | `fn double(n: u8) -> u8` | `fn double(n: i64) -> i64` |
| `port` | `fn port() -> u16` | `fn port() -> i64` |
| `keep` | `fn keep(item: &str) -> &str` | `fn keep<A>(item: A) -> A` |

The separate checks also disagree on what is valid. `knave check` skips the library root when the entry loads it, so on `main` at `1d39afb4a` it accepts each of these projects, and `knave build` then refuses it:

- The library exports `(defn label (thing) (:name thing))`, and only a struct of the program has `:name`. The library crate reports `L0408`.
- The same `label` in a library where two structs have `:name` and no library code calls it. The library crate fails in rustc with `E0433`, ``cannot find module or crate `field_traits` ``.

## Options

### Question 1: what decides the types of a library function

| Option | Result |
| --- | --- |
| A, one check of the whole project, emitted as two crates | The entry and the library root are checked as one program, and each module emits into one of the two crates. Every program keeps the types it has today. The library crate's signatures depend on the program's uses, as `double` at `u8` does |
| B, the library alone | The library is checked first, and the program is checked against its finished signatures. The rlib never depends on the program. `(listen (port))` and `(double (the u8 4))` above become `L0401`, so moving a function from `src/main.knv` into `src/lib.knv` can break a program, and pinning gains an exception at the library root that a listed library does not have |
| C, the whole project in the library crate | The library crate also holds the program's modules, and the binary is `fn main() { shelf::main::main() }`. No reference crosses the crates except `main`. The rlib then holds the program, every edit of the program recompiles the library, and the library's functions are not separate from the program's |

**Recommendation: A.** It keeps one typing rule and asks the user for no annotation.

For the project above with a `point` struct, a trait `headed` and a module `text/pad` added, option A emits:

```rust
// lib.rs, crate `shelf`
pub fn double(n: u8) -> u8 {
    n * 2
}

pub fn port() -> u16 {
    8080
}

pub mod text {
    pub mod pad {
        pub fn pad(text: &str) -> String {
            format!("  {}", text)
        }
    }
}

pub mod rt { /* the runtime parts that either crate uses */ }
```

```rust
// main.rs
use shelf::rt;

use shelf::Headed;

fn listen(p: u16) {
    println!("{}", p)
}

fn main() {
    crate::rt::restore_default_sigpipe();
    println!("{}", shelf::double(4));
    println!("{}", shelf::text::pad::pad("a"));
    println!("{}", shelf::Point { x: 1.0, y: 2.0 }.head_of());
    listen(shelf::port())
}
```

### Question 2: which crate holds an item

| Option | Result |
| --- | --- |
| A, by module | The library crate holds every module that the library root loads, through any number of `use` forms, the prelude's and listed libraries' included. The program crate holds the rest. A module is never split, so an item private to its module stays private |
| B, by item | The library crate holds what the library's definitions reach. A prelude function that only the program calls stays in the program crate, but a prelude module is then split over two crates, and its private helpers become `pub` |

**Recommendation: A.** The library crate can hold a prelude function that only the program calls, such as `shelf::prelude::iterator::sum`.

The runtime module `rt` cannot be split either. A generic library function bounded by `rt::Show` takes a program's struct only when that struct implements the library crate's `Show`. Two crates that each had an `rt` would have two unrelated `Show` traits. So the library crate holds the one `rt`, with the parts that either crate uses.

### Question 3: a generic library function that the program uses at its own type

`(keep kia)`, where `kia` is a `car` that `src/main.knv` declares, is the only use of `keep`. Today's rule emits `fn keep(item: Car) -> Car`, and the library crate cannot name `Car`, because the program depends on the library.

| Option | Result |
| --- | --- |
| A, `keep` stays generic | The library crate emits `fn keep<A>(item: A) -> A`, as it does for a function used at two types, and rustc instantiates it in the program crate |
| B, `keep` moves to the program crate | A library function's crate depends on its uses, and the library crate lacks a function it exports |

**Recommendation: A.** rustc instantiates generic functions across crates from the rlib's metadata, so Knave emits no copy.

### Question 4: an `impl` that belongs to neither crate

`src/main.knv` may write `(impl headed (vec int) ...)` today, where `headed` is the library's trait, or `(impl display point ...)`, where `point` is the library's struct. In one crate, Rust accepts both. In two crates, Rust refuses both with `E0117`, because the program crate defines neither the trait nor the type.

| Option | Result |
| --- | --- |
| A, an error | `L0445`, which already reports `(impl display (vec int) ...)` for the same Rust rule, also covers the library crate's traits and types. Its help names the library module to move the `impl` to |
| B, the `impl` moves to the library crate when its methods use no program item | An `impl`'s crate depends on its body, so an edit to a method body can make its header an error |
| C, such a project builds without linking | One `impl` changes how the whole project builds, and the shared functions compile twice again |

**Recommendation: A.** It is Rust's own rule, and the fix moves one form. It refuses programs that build today.

## Recommendation

Check the project once, and emit it as two crates split by module. The rules it would set:

### Cross-crate paths

1. **Linking.** When a project's entry and library root both exist and the entry's program loads a module that the library root also loads, the prelude's aside, the program links the library crate. When they share no such module, each crate builds alone, as today.
2. **One check.** `knave build`, `knave run` and `knave check` of the entry, named or by default, check the entry and the library root as one program with two roots, whether or not the entry loads the library root. An error prints once, because one check finds it.
3. **Modules.** The library crate holds each module that the library root loads, and the program crate holds the rest. The library root is the library crate's root, and the entry is the program crate's.
4. **Paths.** An item of the same crate keeps its path. From the program crate, an item of the library crate is `<crate>::<module path>::<item>`, and an item of the library root is `<crate>::<item>`. A trait's `use` line takes the same path. The library crate never names the program crate.
5. **The crate's name.** `<crate>` is the project's name with each `-` written `_`. It takes the next free number, as `shelf_2`, when the program crate has a module of that name, when a dependency has it, when it is `std`, `core`, `alloc`, `proc_macro` or `test`, or when it is `crate`, `self` or `super`. Another Rust keyword is a raw identifier. Only the name in the program's Rust changes, not the rlib's.
6. **An entry that the library loads.** The library crate then holds the entry's module, and the program crate is only a `fn main()` that calls it and holds the start-up call and the error printing of a `result` `main`.

### What the library exports for the program

7. **Items.** An item that the program crate names is `pub`: each export, as today, and an unexported item that a library macro's expansion names from a program module, which is `pub(crate)` today. A struct's fields follow the struct. Every other item keeps its visibility. Knave's own `export` rule does not change, so a `use` of an unexported name stays `L0205`.
8. **Modules.** A module on the path of such an item is `pub mod`.
9. **The runtime.** The library crate holds `pub mod rt`, with each part that either crate uses. A program crate that uses the runtime has `use <crate>::rt;` at its root, so `crate::rt::` in a prelude template resolves in both crates.
10. **Field traits.** A field trait that bounds a library function is in the library crate's `pub mod field_traits`, and its `impl` for a program's struct is beside that struct. A field trait that bounds only program functions stays in the program crate.
11. **Emission roots.** The library crate still emits every definition of the project's own modules that it holds, used or not, so every library function reaches rustc. The program crate emits what `main` reaches.

### Generic instantiation across crates

12. **Concrete types.** A library function whose every use gives one concrete type emits that type, as today, when the library crate can name it. The uses in both crates count.
13. **Program types.** A type that holds a struct or enum of the program crate never replaces a type parameter of a library function. The parameter stays, and rustc instantiates it in the program crate.
14. **Field reads.** A field read in a library module that only program structs reach keeps its field bound, also when one struct declares the field, so `label` emits `fn label<A: HasName>(thing: &A) -> &String`. A field whose own type is a program type cannot be the read of a library function's bound. It is `L0407` at the read when the bound is inferred and `L0427` when it is written, with a note that names the type and the program module that declares it.
15. **No program type in the library crate.** Any other library item whose type can only be a program type is a Knave error at that item, never a rustc error.
16. **Literals.** A literal takes one type across the project. A `port` that the library uses as `u16` and the program as `i32` is `L0401`, as it is within one program.
17. **Implementations.** An `impl` in a program module needs a trait, an implementor or a trait argument that the program crate defines, by Rust's orphan rule. Any other is `L0445`, whose help names the library module of the trait or of the type. Derived traits and structural `impl`s follow their type's module, so a library struct that only the program prints has its `Show` in the library crate.

### Building

18. **Order.** `knave build` compiles the library crate, then the binary against its rlib. When the library crate fails in rustc, the binary is not compiled. The rlib and the binary keep their paths, and `-o` keeps its meaning.
19. **rustc.** The binary is built with `--extern <crate>=<rlib>`.
20. **Cargo.** The binary's manifest lists the library crate's directory as a `path` dependency under the key `<crate>` with a `package` rename, so the library target keeps the hash in its name. It also excludes that directory from its `[workspace]`. One `cargo rustc --bin` builds both, and Cargo reuses the library when `lib.rs` has not changed. Knave maps each rustc error through the span map of the crate that Cargo names.
21. **`run`.** `knave run` of the entry builds as `knave build` does, so the two leave the same binary and accept the same programs.
22. **One crate elsewhere.** `test`, `task`, `emit` and `build` or `run` of any other file still make one crate, and rules 13 to 17 do not apply to them. `knave emit` prints the entry's program as one crate, so that its output compiles by itself.
23. **A root that does not load.** When the entry or a written `:lib` is missing, the other root is checked and built alone, and errors and exit codes keep RFC 0085's order.

Once accepted, this RFC replaces rule 6 of RFC 0085 and the decision D146, in which a function that the program uses compiles in both crates. It also replaces, for `knave check`, the rule of [RFC 0083](0083-library-root-in-check-and-lint.md) that checks the library root as its own program. `knave lint` keeps that rule.

**What it costs the user.** Three kinds of project that `knave build` accepts today become errors: an `impl` that rule 17 refuses, a literal that rule 16 refuses in a project whose entry does not load the library root, and a type error in a library root that `knave run` does not load today.

## Decision

Pending the project owner. Three points need an explicit answer, because each has a workable alternative:

1. Whether library signatures may depend on the program's uses (question 1, option A), or the library is checked alone (option B).
2. Whether an `impl` that belongs to neither crate is `L0445` (question 4, option A).
3. Whether `knave run` links as `knave build` does (rule 21), or keeps compiling only what `main` reaches as one crate. The second is faster in a debug build, by the table below, but `run` then accepts projects that `build` refuses.

## Rejected options and why

These are the options that the recommendation leaves out. The project owner has not ruled on them.

- **The library checked alone:** a program that compiles today needs annotations, and pinning gains an exception at the library root.
- **The whole project in the library crate:** the rlib holds the program, and an edit of the program recompiles the library.
- **Items split one by one:** prelude modules are split, and their private helpers become `pub`.
- **A generic function moved to the program crate:** the library crate lacks a function that it exports.
- **An `impl` moved by what its body uses:** an edit to a method body makes its header an error.
- **No linking for a project with such an `impl`:** one form changes how the project builds.
- **A separate crate for the runtime:** it adds a third rustc run to every build, and `rt` in the library crate already gives both crates one set of traits.
- **An associated type for a field trait's read:** it would allow the reads that rule 14 refuses, but every field trait would be harder to read to serve a library function that returns a type its library cannot name.

## Prototype

Local branch `design-library-link-prototype`, on `1d39afb4a`, not pushed. With `KNAVE_LINK` set, `knave build` links through the rustc route. The 243 unit tests under `emit::` pass on it.

**What it shows.** A project whose program uses the library's functions, struct, trait, static, field reader and generic functions, and the library's trait on its own struct, builds linked and prints the same output as `knave run` does unlinked. The Rust above comes from it. It confirms rules 3, 4, 9, 11, 12 and 13, and rule 14 for a field that two library structs declare. It also confirms that an `impl` of the library's `headed` for `(vec int)` in `src/main.knv` fails with `E0117` without rule 17.

**What it does not build.** It checks the library alone first to learn its modules, so rule 2 and the one-struct case of rule 14 are not built. Neither are rules 5, 6, 15 and 17, the errors of rule 14, or the Cargo route. It makes every `pub(crate)` item of the library crate `pub`, which is more than rule 7 allows. An entry that shares a module with the library root without loading that root, and an entry that the library loads, both panic in it.

**Checked by hand.** With the emitted crates in the layout of rule 20 and no other dependency, Cargo built and ran the program, reused the library after an edit to `main.rs` alone, and named the library target in a library error. Without the `exclude`, Cargo stops with `multiple workspace roots found in the same workspace`. With rustc, a program module `shelf` hides a crate `shelf`, and `--extern shelf_2=<rlib>` avoids it. An extern crate named `std` breaks the program, and `crate` cannot be written as a raw identifier.

**Build cost.** CPU seconds of user and system time, on a library of 300 functions that the program calls once each. Medians of five debug builds and three release builds, with the `local` profile of `knave` on a machine under other load:

| Build | Debug | Release |
| --- | --- | --- |
| Two crates, as today | 2.72 | 11.80 |
| Linked | 1.64 | 5.66 |
| The entry alone, as `run` builds today | 1.45 | 6.73 |

The front end is about 0.1 s of each. The linked time includes the prototype's extra check of the library.

**Run cost.** In a release build, a loop of 400 million calls to a small library function ran in 1.11 s in one crate and 1.12 s linked. A hand-written Rust pair with a larger function that calls a private helper ran in 1.44 s both ways. rustc does not inline every function across crates without link-time optimization, so a larger function that rustc inlines in one crate can cost more when linked, as in any Cargo package.

## Rule

[docs/language.md: Projects](../docs/language.md#projects): the paragraph on what `build` with no file builds and the one on building through Cargo state the linking, the order and the manifests. The paragraph on `check` with no file states the one check.

[docs/language.md: Types](../docs/language.md#types): the paragraph on a function whose every use gives one concrete type gains rule 13.

[docs/language.md: Field keywords](../docs/language.md#field-keywords): the paragraph on a field read whose value has an unknown type gains rule 14.

[docs/language.md: Names in Rust](../docs/language.md#names-in-rust): the crate's name and its numbering.

[`L0445`](../expand/src/diagnostic/explanations/L0445.md), [`L0407`](../expand/src/diagnostic/explanations/L0407.md) and [`L0427`](../expand/src/diagnostic/explanations/L0427.md): each explanation page gains its case across the two crates.
