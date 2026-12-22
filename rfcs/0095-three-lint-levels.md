# RFC 0095: three lint levels

**Status:** Proposed
**Date:** 2026-12-22

## Problem

[RFC 0073](0073-lint-exit-and-lints-section.md) gives the `lints` section three level words, `allow`, `warn` and `deny`, but a lint has four behaviors. A lint with no written level prints and fails `knave lint`. A lint written at `warn` prints and passes. No word names the first behavior, which causes three problems:

- **Writing `warn` makes a lint weaker.** `(unreachable-arm warn)` looks like a statement of the default, and it stops `knave lint` from failing.
- **A lint that is off by default cannot fail `knave lint` as a warning.** [RFC 0084](0084-folder-modules-and-lint-defaults.md) lets `prelude/lint` give a lint the default `allow`, as it does for `needless-type` and `needless-derive`. A project turns such a lint on by writing a level. `warn` passes `knave lint`, and `deny` prints an error. Neither gives the behavior that every other lint has with no entry.
- **CI passes on a lint that a project turned on.** The workflow that `knave new` writes runs `knave lint` and relies on its exit code.

## Options

Both options keep the source form, and neither changes the emitted Rust:

```lisp
(defproject browser
  (lints (unused-binding allow) (needless-type warn) (unreachable-arm deny)))
```

### A. Three levels with one meaning each

Every lint is at one of three levels. A lint with no entry is at its default level, and the behavior depends only on the level, not on whether the project wrote it.

| Level | A command that reports the lint | `knave lint` exit | Exit of any other command that reports it |
| --- | --- | --- | --- |
| `allow` | prints nothing | 0 | 0 |
| `warn` | prints a warning | 1 | 0 |
| `deny` | prints an error | 1 | 1 |

An exit of 0 means that the lint does not fail the command. An error in the program still does.

### B. Keep RFC 0073's levels

A written `warn` prints and passes `knave lint`, and a lint with no level keeps a fourth behavior that no word names. A project can print a lint without failing `knave lint`, but the three problems above stay.

## Prototype

A throwaway patch made a written `warn` fail `knave lint`, which is option A's only change in behavior. The debug compiler with the patch and the one without it ran on the same project, whose one lint is an unreachable `match` arm, `L0803`. Each cell is the exit code:

| Level | `lint` today | `lint` under A | `check`, `build` and `run`, today and under A |
| --- | --- | --- | --- |
| none written | 1 | 1 | 0 |
| `warn` | **0** | **1** | 0 |
| `allow` | 0 | 0 | 0 |
| `deny` | 1 | 1 | 1 |

Two more projects gave these results:

- `knave test` and `knave task`, on a test and a task that load the module with the arm, exit 0 at `warn` and 1 at `deny`, today and under A.
- `(needless-type warn)` exits 0 from `knave lint` today and 1 under A. `knave check` exits 0 and prints nothing in both.

## Recommendation

Option A, with these details:

- **The default is a level.** A lint with no entry in the `lints` section takes the level of its `lint-default` entry in `prelude/lint`. A lint with no `lint-default` entry is at `warn`. The compiler states that one fallback in `LintLevels`, and it names no lint, so RFC 0084's rule that no lint states its default level in Rust holds. `LintSetting::Unset`, the fourth behavior, goes away.
- **`knave lint` fails exactly when it prints a lint.** Under A, a lint that prints is at `warn` or `deny`, and both fail. The rule needs no exception for a level.
- **`deny` fails each command that reports the lint.** `check`, `build`, `run`, `test` and `task` report the lints that the compiler finds, such as `unreachable-arm`. The rules of `prelude/lint`, `needless-type` and `needless-derive` run only in `knave lint`. For those, `deny` differs from `warn` only in printing an error, because no other command looks for them.
- **A path filters before the exit code.** `knave lint <path>` fails on the lints under the path, not on those that the filter drops.
- **Writing a lint's default level is allowed and changes nothing.** `(unreachable-arm warn)` is not an error.

### In GitHub Actions

The step that `knave new` writes needs no change. It fails the job on a lint at `warn` or `deny`:

```yaml
name: Lint
on: [push, pull_request]
jobs:
  lint:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: ./.github/actions/setup-knave
      - run: knave check
      - run: knave lint
```

A project that wants the lints printed without failing the job says so in its own workflow, on the step:

```yaml
      - run: knave check
      - run: knave lint
        continue-on-error: true
```

`knave check` stays a step of its own, so an error or a lint at `deny` that `knave check` reports still fails the job.

### What option A costs

- No level prints a lint and passes `knave lint`. A project chooses between `allow`, a fix, and a step that continues on error.
- `continue-on-error` covers the whole step, so it cannot let one lint pass and fail on another. It also lets pass a `deny` on a lint that only `knave lint` finds.
- `knave upgrade` rewrites `.github/workflows/knave.yml`, which runs `knave lint` as a step that fails the job. A project that wants the second form deletes that workflow, which `knave upgrade` does not write back, and keeps its own.
- A project that writes `warn` today gets exit 1 from `knave lint` after the build. The build is a breaking change, released with the label `release:minor`, with no migration text.

## Decision

The project owner chose option A on 2026-11-19: three levels with one meaning each, no unnamed default, and a written `warn` that fails `knave lint`. The roadmap holds the rule as decision `rm-a7a1`: "Three lint levels: allow is silent, warn fails knave lint, deny fails every command". Later decisions set the defaults that differ from `warn`: `needless-type` (`rm-1ac4`), `needless-derive` (`rm-47ff`) and `folder-modules` (`rm-82e9`) are at `allow`.

**This RFC supersedes RFC 0073's levels rule.** The rule is these two parts of RFC 0073's Decision:

- "`knave lint` exits 1 when it prints a lint at its default level", which becomes: when it prints a lint;
- "`warn` prints without failing", which becomes: `warn` prints and fails `knave lint`.

The rest of RFC 0073 stands: only the `L08xx` codes affect the exit code, no command-line flag changes a level, an entry holds at most one level and one threshold, only the root project's section applies, and `src/cli/` applies the levels once, where a lint prints.

When this RFC is accepted, RFC 0073's status line gains: "Superseded by [RFC 0095](0095-three-lint-levels.md) for its levels rule: a written `warn` that passes `knave lint`, and a default that is no level."

## Rejected options and why

- **B, RFC 0073's levels:** a lint has a behavior that no word names, writing `warn` weakens a lint, and a lint that is off by default cannot be turned on with the behavior of the others.
- **A `lint-default` entry for every lint, with no fallback:** each new lint would need an entry that says `warn`, and a forgotten entry would need a check of its own.

## Rule

`docs/language.md` states RFC 0073's rule until the build of `rm-189f` lands. That build changes:

- [docs/language.md: Lints](../docs/language.md#lints): the table takes option A's rows in place of "none written", the paragraph after it says that a lint with no default is at `warn`, and the link to RFC 0073 for the exit code becomes a link to this RFC.
- `tests/cli.rs`: `lint_passes_on_a_warned_lint_and_prints_it`, `lint_prints_a_warned_needless_type_and_exits_zero` and `lint_prints_a_warned_needless_derive_and_exits_zero` pin the old exit code, so they change to exit 1.
