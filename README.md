# Knave

[![CI](https://github.com/knave-lang/knave/actions/workflows/ci.yml/badge.svg)](https://github.com/knave-lang/knave/actions/workflows/ci.yml)
[![release](https://img.shields.io/github/v/release/knave-lang/knave)](https://github.com/knave-lang/knave/releases/latest)
![line coverage](https://img.shields.io/badge/line%20coverage-99%25-brightgreen)
[![Nix flake](https://img.shields.io/badge/nix-flake-5277C3?logo=nixos&logoColor=white)](#develop)
[![Rust 2024](https://img.shields.io/badge/rust-2024-B7410E?logo=rust&logoColor=white)](https://doc.rust-lang.org/edition-guide/rust-2024/)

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
       "Errors worth reading."))
```

[knave-lang.org](https://knave-lang.org) is the Knave website.

[docs/language.md](docs/language.md) describes the language.

## Install

Install the compiler with [Cargo](https://www.rust-lang.org/tools/install):

```sh
cargo install --locked knave
```

The compiler runs the `rustc` and `rustfmt` on your `PATH`, and needs Rust 1.88 or later.

If you use [Nix](https://nixos.org/download/), install the compiler with the `rustc` and `rustfmt` that CI tests against:

```sh
nix profile install github:knave-lang/knave
```

To download a prebuilt binary instead of building it, run [`cachix use rslisp`](https://docs.cachix.org/installation) first.

## Getting Started with Knave

`knave new` generates the foundations of a fresh Knave application:
```
knave new my-app
cd my-app
```

A program starts at `main`, as `my-app/src/main.knv` shows:

```clojure
(export greeting)

(defn greeting () "hello")

(defn main () (println (greeting)))
```

Try the following commands:

```sh
cd my-app

knave run
knave emit
knave lint
knave fmt
knave test
knave --help
```

## Develop

The repository uses a [Nix](https://nixos.org/download/) flake.

1. Enter the development shell:

   ```sh
   nix develop
   ```

   If you use [direnv](https://direnv.net/), run `direnv allow` once instead. The shell then loads when you enter the directory.

2. Run the light tests locally, such as `cargo test --test stages expand_fixtures`. [AGENTS.md](AGENTS.md) lists which tests are light.

   Run the heavy tests on GitHub Actions: push your branch and dispatch the `Heavy tests` workflow, as [docs/pull-requests.md](docs/pull-requests.md) describes. CI runs the coverage, CRAP and emitted-Rust lint checks on each ready pull request. Off GitHub Actions, a heavy test fails at once. Only the project owner's local override lets one run there.

3. Build the compiler:

   ```sh
   nix build
   ```

   The binary is `result/bin/knave`. To install a checkout without Nix, run `cargo install --locked --path .`.

Run `nix fmt` to format the Nix files, and `nix flake check` to build the package and run the checks that `cargo xtask coverage` leaves out.

## Contribute

Read [AGENTS.md](AGENTS.md) before you change the code. It holds the rules for this repository and lists the commands a change must pass. Follow [docs/diagnostics.md](docs/diagnostics.md) when you add or change a compiler error.
