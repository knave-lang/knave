# Knave

[![CI](https://github.com/knave-lang/knave/actions/workflows/ci.yml/badge.svg)](https://github.com/knave-lang/knave/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/knave-lang/knave)](https://github.com/knave-lang/knave/releases/latest)
![line coverage](https://img.shields.io/badge/line%20coverage-99%25-brightgreen)
[![Nix flake](https://img.shields.io/badge/nix-flake-5277C3?logo=nixos&logoColor=white)](#working-on-the-compiler)
[![Rust 2024](https://img.shields.io/badge/rust-2024-B7410E?logo=rust&logoColor=white)](https://doc.rust-lang.org/edition-guide/rust-2024/)

[knave-lang.org](https://knave-lang.org)

> [!WARNING]
> **Knave is experimental.** Expect breaking changes to the syntax, the prelude and the command line in any commit.

```clojure
(def knave
  "A small Lisp for humans and agents
  that infers types and ownership
  and compiles to readable Rust.")

(def values
  (vec "Few rules, no exceptions."
       "Small compiler, big prelude."
       "No clones or allocations you did not write."
       "Interpret while you iterate, compile when you ship."
       "Errors that teach the language."))
```

## Install
### Cargo

```
cargo install --locked knave
```

The compiler runs the `rustc` and `rustfmt` on your `PATH`, and needs Rust 1.88 or later.

### Nix
```
nix profile install github:knave-lang/knave
```

### Prebuilt Binary ([`Cachix`](https://docs.cachix.org/installation))

```sh
cachix use rslisp
```

## Getting Started with Knave

`knave new` generates the foundations of a fresh Knave application:
```
knave new my-app
cd my-app
```

A program starts at `my-app/src/main.knv`:

```clojure
(use greeting greeting)

(defn main () (println (greeting "world")))
```

Try the following commands:

```
cd my-app

knave run
knave emit
knave lint
knave fmt
knave test
knave --help
```

## Working on the Compiler

The repository uses a [Nix](https://nixos.org/download/) flake.

1. Enter the development shell:

   ```
   nix develop
   ```

   If you use [direnv](https://direnv.net/), run `direnv allow` once instead.

2. Run the light tests locally, such as `cargo test --test stages expand_fixtures`.

   Before your pull request is ready, run the heavy tests on GitHub Actions: push your branch and dispatch the `Heavy tests` workflow, as [docs/pull-requests.md](docs/pull-requests.md) describes. CI runs the heavy tests and the coverage, CRAP and emitted-Rust lint checks on each ready pull request.

3. Build the compiler:

   ```
   nix build
   ```

   The binary is `result/bin/knave`. To install a checkout without Nix, run `cargo install --locked --path crates/knave`.

Run `nix fmt` to format the Nix files, and `nix flake check` to build the package and run the checks that `cargo xtask coverage` leaves out.

## Contribute

Read [AGENTS.md](AGENTS.md) before you change the code. It holds the rules for this repository and lists the commands a change must pass. Follow [docs/diagnostics.md](docs/diagnostics.md) when you add or change a compiler error.
