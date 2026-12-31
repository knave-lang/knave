# RFC 0095: three lint levels

**Status:** Accepted. Built, and `docs/language/lints.md` and `docs/language/project-file.md` state it.
**Date:** 2026-12-30

## Problem

[RFC 0073](0073-lint-exit-and-lints-section.md) gives the `lints` section three level words, `allow`, `warn` and `deny`, but a lint has four behaviors. A lint with no written level prints a warning and fails `knave lint`. A lint written at `warn` prints a warning and passes. No word names the first behavior, which causes three problems:

- **Writing `warn` makes a lint weaker.** `(unreachable-arm warn)` looks like a statement of the default, and it stops `knave lint` from failing.
- **A lint that is off by default cannot get the behavior of the others.** [RFC 0084](0084-folder-modules-and-lint-defaults.md) lets `prelude/lint` give a lint the default `allow`, as it does for `needless-type`. A project turns such a lint on by writing a level. `warn` passes `knave lint`, and `deny` prints an error.
- **A warning fails the command.** Clippy, ESLint and Biome exit 0 on warnings, and each has a flag that makes warnings fail.

## Options

Every option keeps the source form, and none changes the emitted Rust:

```lisp
(defproject browser
  (lints (unused-binding allow) (needless-type warn) (unreachable-arm deny)))
```

### A. Three levels, and a flag that makes `warn` fail

Every lint is at one of three levels. A lint that the project does not list is at its default level. The behavior depends only on the level, not on whether the project wrote it.

| Level | `knave lint` prints the lint | `knave lint` exit | `knave lint --deny-warnings` |
| --- | --- | --- | --- |
| `allow` | no | 0 | prints nothing, exit 0 |
| `warn` | as a warning | 0 | prints an error, exit 1 |
| `deny` | as an error | 1 | prints an error, exit 1 |

An exit of 0 means that the lint does not fail the command. An error in the program still does.

### B. Three levels, and `warn` fails

`allow` and `deny` act as in A, and `warn` prints a warning and fails `knave lint`. There is no flag.

### C. Keep RFC 0073's levels

A lint with no written level keeps a fourth behavior that no word names.

## Recommendation

Option A, with these details:

- **Each lint states its own default.** Every lint has a `lint-default` entry in `prelude/lint`, and `allow`, `warn` and `deny` are all valid there. No rule limits the choice: a later lint takes the level that suits it by writing it in its entry. `knave` does not build while a lint has no entry, so no default is unwritten and Rust states none.
- **Today's defaults.** `needless-type`, `needless-derive` and `folder-modules` are at `allow`, and every other lint is at `deny`. This is a choice for each of these lints.
- **Only `knave lint` reports a lint.** No other command prints a lint or fails on one, at any level, so `deny` fails `knave lint` alone.
- **`--deny-warnings` treats each lint at `warn` as `deny`.** It leaves a lint at `allow` silent. It changes no warning that is no lint, such as `L0217`: such a warning has no level.
- **A path filters before the exit code.** `knave lint <path>` fails on the lints under the path, not on those that the filter drops.
- **Writing a lint's default level is allowed and changes nothing.**

### In GitHub Actions

The workflow that `knave new` writes runs `knave lint`, which fails the job on a lint at `deny` and passes on one at `warn`. A project that wants its CI to fail on both runs the flag in a workflow of its own:

```yaml
      - run: knave lint --deny-warnings
```

### What option A costs

- A CI step that runs plain `knave lint` passes with warnings.
- A lint that prints today as a warning by default prints as an error. The exit code of `knave lint` stays 1.
- The build is a breaking change, released with the label `release:minor`, with no migration text.

## Decision

The project owner chose option A on 2026-12-30. The roadmap holds the rule in these decisions:

- `rm-2d10`: `allow` prints nothing and passes, `warn` prints a warning and passes, `deny` prints an error and fails, and `knave lint --deny-warnings` treats `warn` as `deny`. It replaces the earlier choice of option B.
- `rm-b658`: the default of each lint that exists today.
- `rm-d9b4`: the defaults of `rm-b658` are a choice for each lint and no rule, and any of the three levels is a valid default. It holds where `rm-b658` says otherwise.
- `rm-03ec`: only `knave lint` reports lints.

**This RFC supersedes RFC 0073's levels rule.** The rule is these parts of RFC 0073's Decision:

- "`knave lint` exits 1 when it prints a lint at its default level", which becomes: when it prints a lint at `deny`;
- "with no command-line flag", which becomes: `--deny-warnings` makes `warn` fail.

The rest of RFC 0073 stands: an entry holds at most one level and one threshold, only the root project's section applies, and `src/cli/` applies the levels once, where a lint prints.

## Rejected options and why

- **B, `warn` fails:** a warning passes in most linters, and a project could not print a lint without failing on it.
- **C, RFC 0073's levels:** a lint has a behavior that no word names, writing `warn` weakens a lint, and a lint that is off by default cannot be turned on with the behavior of the others.
- **A fallback level for a lint with no `lint-default` entry:** the compiler would state a default in Rust, and a forgotten entry would go unnoticed.

## Rule

[docs/language/lints.md: Rules and levels](../docs/language/lints.md#rules-and-levels)
