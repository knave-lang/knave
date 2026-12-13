# The ownership check on each check run

Roadmap item rm-8269, from rslisp item 103 (issue #40).

## Question

`CheckRuns` in `src/check.rs` type checks the program, then runs the ownership check, once per check run. A program with open literals or pinned generics takes two or three check runs, and each run checks ownership over the whole program again. How much does each run cost on `evaluator` and `literal_inference`, which runs can reuse an earlier run's result, and what change should be built?

## Recommendation

**Build A: skip the ownership check on a check run that is neither the first nor the last.** It changes no output on any fixture, saves 15.9M instructions (7.9%) on `evaluator` and 59.1M (7.8%) on `call_chain`, and saves nothing on `literal_inference`.

The saving on `literal_inference` needs B, a reduced ownership check on the first run, which changes the verdict of four fixtures. B needs the project owner's decision before it is built.

## Instructions on each run

Measured with callgrind on the compiler built with the benchmark profile of `cargo xtask bench measure`, running `emit` on the corpus entry. The ownership figure is the inclusive cost of each call of `OwnershipChecker::check`. Counts are local; CI's counts differ.

| Entry | Run | Kind | Pins | Literal generics left | Ownership instructions |
| --- | --- | --- | --- | --- | --- |
| `evaluator` | 1 | open | 0 | 1 | 23.45M |
| `evaluator` | 2 | open | 1 | 1 | 23.46M |
| `evaluator` | 3 | defaulting | 1 | 0 | 23.44M |
| `literal_inference` | 1 | open | 0 | 91 | 59.48M |
| `literal_inference` | 2 | open | 91 | 0 | 59.44M |

The ownership check costs 70.4M of `evaluator`'s 200.7M front end (35%) and 119.0M of `literal_inference`'s 497.6M (24%). The issue's figures, 64.9M and 123.9M, came from an older compiler.

No single phase dominates. `LoanConflicts::check` is the largest at 15%, then `record_regions`, the closure kind passes, the move checker and the mode rewrite. Each walks every definition.

## What each run's result is used for

| Run | Read by |
| --- | --- |
| The first run, when another run follows | `learn_from`: the inferred copies from the move checker, and `InPlaceChanges`, which reads the `mut` types that the mode rewrite writes. Nothing else. |
| A later run that is not the last | Nothing, except that `LiteralDefaults::of` reads the parameter types of the last open run after the mode rewrite. Its errors would stop the compile. |
| The last run | Everything: emit reads the whole checked program. |

`CheckRuns` knows before the ownership check whether a run is the last. The instantiation report, built before the ownership check, gives the new pins, and an open run that leaves literal generics is followed by a defaulting run.

So `evaluator`'s second run is never read, and its first run is read only for two small facts. `literal_inference`'s first run is read only for those two facts, which are both empty on this entry.

The typed input to the ownership check barely changes between runs. On `evaluator`, 86 of 89 definitions are identical between runs 1 and 2, and 88 of 89 between runs 2 and 3. On `literal_inference`, 374 of 465 are identical: only the 91 pinned definitions change.

## Designs measured

Each design was prototyped behind an environment variable and measured on every corpus entry. Its `emit` output, standard error and exit code were compared with today's on the 1,156 `check`, 512 `emit` and 890 `run` fixtures and the 11 corpus entries.

- **A. Skip later runs that are not last.** A run that is not the first and is followed by another run skips the ownership check.
- **B. A plus a learning check on the first run.** When the first run is followed by another, it runs the ownership check only up to the move checker: mode inference, the mode rewrite, function value modes, closure kinds and the move checker. These give what `learn_from` reads. It skips `PlaceArguments`, `AliasedChanges`, `ReturnedClosureUses`, `StoredClosures`, `ReturnedBorrows`, `OwnershipNeeds`, `record_regions`, `LoanConflicts`, `KeptTemporaries` and `DeferredTemporaries`. If the passes it runs report an error, the run falls back to the full check, so a refused program reports what it reports today.

Whole front end of `emit`, in millions of instructions, with the ownership check's share in parentheses:

| Entry | Today | A | B |
| --- | --- | --- | --- |
| `evaluator` | 200.74 (70.37) | 184.84 (47.04) | 179.08 (39.31) |
| `literal_inference` | 497.60 (118.96) | 497.80 (119.03) | 482.78 (99.27) |
| `call_chain` | 754.71 (245.87) | 695.62 (164.04) | 674.57 (137.00) |
| `many_modules` | 814.14 (185.77) | 814.14 (185.77) | 789.90 (153.73) |
| `macro_heavy` | 983.37 (133.91) | 983.37 (133.91) | 966.75 (111.83) |
| `deep_nesting` | 500.53 (157.34) | 500.54 (157.34) | 489.77 (141.33) |
| `matrix_geometry` | 136.95 (40.52) | 136.96 (40.52) | 131.92 (33.70) |
| `warehouse` | 138.20 (39.92) | 138.20 (39.92) | 133.25 (33.25) |
| `documented_defn` | 4.62 (0.38) | 4.63 (0.38) | 4.57 (0.31) |

`generic_types` and `empty_program` take one run and do not change.

The learning check costs about two thirds of a full check: 15.7M of 23.4M on `evaluator`, 39.8M of 59.5M on `literal_inference`.

**A changed no output.** Every fixture and corpus entry gave the same emitted Rust, diagnostics and exit code.

**B changed four fixtures.** Each is a program whose first run, on the unpinned typing, fails a pass that B skips, while the last run, on the pinned typing, passes it or fails it differently:

- `check/field_read_refused_held_let_bound_read.knv`, `check/field_read_refused_held_box_let_return.knv` and `run/field_trait_held_literal_let.knv` are refused today with L0510, because `(:v b)` borrows from a `(box t)` whose `t` is still generic. B accepts them: after pinning, `t` is `int` and the read copies.
- `check/aliased_change_of_copy.knv` reports one L0516 today and three under B, because `swap!`'s parameters are `int` after pinning.

In each case B reports the verdict on the program that is emitted, which is the verdict the user would expect. But it changes what the language accepts, and three of the fixtures pin today's refusal by name. That is a decision for the project owner, not a choice for the build.

A full check on the first run that keeps every refusal leaves no saving, so B cannot be built without these changes.

## Reuse across runs

A third design, C, would keep each definition's ownership result from the earlier run and recheck only the definitions whose typed input changed. It could save most of the last run on `literal_inference`, where 80% of definitions are unchanged. But the mode inference, the closure kinds and the regions are fixed points over the whole program, so a definition's result depends on its callees' modes and on lambdas passed through it. C needs that dependency recorded and invalidated, much as rm-1de7 does for impl checks. Measure it after A, and after B if the owner accepts B.

## Changes for A

- `CheckRuns::typed_and_owned` decides, before the ownership check, whether the run is the last: no new pins against the current pinning and, for an open run, no literal generics left. A run that is neither the first nor the last returns empty inferred copies without calling `Gate::inferred_copies`.
- `LiteralDefaults::of` reads the parameter types of the last open run, which today come from the mode rewrite. The prototype gave the same output without the rewrite on every fixture, but the build should make `LiteralDefaults` read the scheme as typed, so the result no longer depends on an ownership pass that may not run.
- Add a unit test in `src/check.rs` that counts ownership checks on a program with an open literal and a pin, in the style of `the_checked_program_counts_the_inferred_expressions_of_every_run`.

Expected saving: 15.9M instructions (7.9%) on `evaluator`, 59.1M (7.8%) on `call_chain`, none on the other corpus entries.
