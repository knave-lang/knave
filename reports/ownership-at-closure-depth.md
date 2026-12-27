# Ownership cost and closure nesting depth

Roadmap item rm-e36c, a follow-up of rm-cbdb.

## Question

With `ClosureKinds` linear, why do `LoanConflicts`, `KeptTemporaries`, `BoundLocals` and `CaptureUses` still grow quadratically with closure depth, and which builds make the whole ownership check linear?

## Answer

Each closure is handled once, but handling it walks everything nested inside it. Three places do this. The three commits on this branch remove them, and the whole ownership check becomes linear on both shapes of the item. At depth 160 it falls from 89.67M to 20.03M instructions on closures passed to a function, and from 122.31M to 9.28M on the binding chain. `emit` output is unchanged on 4,491 files.

This result depends on the `ClosureKinds` commits of rm-c16c, which are not on `main` yet.

## Method

- **Baseline:** commit `37786078c` of the local branch `build-rm-c16c`, which is `main` at `29b813cb1` plus the three `ClosureKinds` commits. "After" adds this branch's three commits.
- **Build:** the benchmark profile of `cargo xtask bench measure`, plus `debug=1` for symbols.
- **Count:** callgrind on `emit`, collecting only under `OwnershipChecker::findings`, with `glibc.malloc.mxfast=0`. Allocator instructions are included, so CI's stage rows are lower.
- **Cost of a pass:** the inclusive cost of the calls that enter it from other code. Callgrind's own totals for recursive functions count nested calls again.
- **passed:** N closures, each passed to `(defn run (f) (f))`, the innermost printing a captured local.
- **binding:** N closures, each binding the next with `local` and calling it, the innermost printing a captured local.

## Measurements

Millions of instructions at depths 40, 80 and 160. Doubling the depth doubles a linear cost and multiplies a quadratic cost by four. Rows overlap: `CaptureUses` and `LocalDefinitions` run almost only inside `LoanConflicts`, and `BoundLocals` inside `KeptTemporaries`.

| Shape | Pass | Before 40 | 80 | 160 | After 40 | 80 | 160 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| passed | whole ownership check | 9.56 | 27.63 | 89.67 | 5.34 | 10.27 | 20.03 |
| passed | `LoanConflicts::check` | 4.16 | 14.38 | 52.64 | 1.40 | 2.74 | 5.41 |
| passed | `LocalDefinitions` | 1.74 | 6.93 | 27.49 | 0 | 0 | 0 |
| passed | `CaptureUses` | 0.91 | 3.70 | 14.83 | removed | | |
| passed | `KeptTemporaries` | 1.47 | 5.73 | 22.46 | 0.10 | 0.20 | 0.40 |
| passed | `BoundLocals` | 1.44 | 5.68 | 22.36 | 0 | 0 | 0 |
| binding | whole ownership check | 6.11 | 24.16 | 122.31 | 2.40 | 4.72 | 9.28 |
| binding | `LoanConflicts::check` | 3.94 | 18.69 | 106.27 | 0.92 | 1.85 | 3.65 |
| binding | `LocalDefinitions` | 2.47 | 14.15 | 90.73 | 0 | 0 | 0 |
| binding | `CaptureUses` | 0.53 | 2.07 | 8.23 | removed | | |
| binding | `KeptTemporaries` | 0.60 | 2.26 | 9.07 | 0.06 | 0.12 | 0.25 |
| binding | `BoundLocals` | 0.56 | 2.18 | 8.91 | 0 | 0 | 0 |
| binding | `DefinitionMoves::check` | 0.28 | 0.71 | 2.09 | 0.15 | 0.29 | 0.57 |

`OuterUses`, which replaces `CaptureUses`, costs 0.56M on passed and 0.39M on binding at depth 160.

## Code whose cost grows with depth

Line numbers are those of `29b813cb1`.

1. **`ClosureCaptures::uses_by_reference`, `src/ownership/loans/closure_captures.rs:80`.** `LoanConflicts` visits each closure once and asks what it lends. The answer calls `CaptureUses::in_body_of`, which walks every nested body, and a new `LocalDefinitions`, whose memo is dropped after one use. Both repeat for each closure.
2. **`LocalDefinitions::expr`, `src/ownership/definitions.rs:39`.** It copies the definitions of each nested closure into the set of every closure around it, so even one call is quadratic when every closure binds something. With cause 1 the binding chain is cubic, which is why it grew 5.7 times from depth 80 to 160. `DeferredClosureLocals` (`deferred_closure_locals.rs:19`) also pays for the copy, inside `DefinitionMoves`. The item does not name that pass.
3. **`KeptTemporaries::returned_tail`, `src/ownership/kept_temporaries.rs:103`.** It builds a `BoundLocals` of the closure's whole body before it looks at the tail. Only a tail that calls a function returning a closure reads it.

rm-cbdb named `ExpressionWalk::place_root` as a leading cost. The function itself only steps through fields. This profile attributes the growth to the capture walks that `BodyWalk::value` starts, and with those removed `LoanConflicts` is linear.

## Proposed builds

**Build 1: land this branch's three commits, after rm-c16c.** They are independent of each other. The third is needed only for `DefinitionMoves`.

| Commit | Change | Cause |
| --- | --- | --- |
| Collect what each closure uses from outside it once | `OuterUses` keeps the places that each closure uses and does not bind, built from the lists of the closures directly inside it. It replaces `CaptureUses` in all four callers. | 1 |
| Collect a closure's locals only for a call that keeps an argument | `FunctionLocals` builds the `BoundLocals` on its first read. | 3 |
| Number the definitions of nested closures in one walk | `DefinitionRanges` numbers definitions in source order. A closure owns one range, and each nested closure a range within it. | 2, in `DeferredClosureLocals` |

The build should also add the passed and binding shapes to `ScaledProgram` in `xtask/src/scaling/scaled_program.rs`, so that CI fails if the growth returns. The change alters no snapshot, so no fixture guards it.

**Build 2, optional: the shapes in the next section.** Move `CapturedReads::of` from `LocalDefinitions` to a shared `DefinitionRanges`, and collect one `BoundLocals` per function that each closure reads through its own range. This removes the repeated walks, but does not make those shapes linear, because their types grow too.

## Other shapes

Whole ownership check, millions of instructions.

| Shape | Before 40 | 80 | 160 | After 40 | 80 | 160 |
| --- | --- | --- | --- | --- | --- | --- |
| closures applied in place | 1.86 | 3.64 | 7.15 | 1.80 | 3.53 | 6.93 |
| each closure takes a closure parameter | 5.48 | 10.66 | 20.99 | 5.42 | 10.44 | 20.57 |
| each closure reads a local of the one around it | 18.96 | 67.01 | 303.54 | 8.62 | 16.73 | 32.88 |
| innermost closure moves a string | 9.73 | 27.34 | 87.96 | 5.54 | 10.28 | 19.59 |
| innermost closure reads a local of every closure around it | 21.89 | 81.57 | 375.92 | 12.46 | 35.21 | 122.03 |
| each closure returns the next | 9.05 | 33.16 | 126.54 | 7.58 | 26.51 | 99.65 |
| each closure ends in a call that keeps a closure | 26.02 | 97.53 | 374.62 | 24.29 | 90.03 | 344.08 |

The last three stay quadratic:

- **Innermost reads every local.** Closure k really borrows k places, so the number of loans is itself quadratic.
- **Returned and kept closures.** The type of closure k spells out the types of all the closures inside it. Cloning, dropping and searching those types in many passes is quadratic. Two repeated walks remain as well: `CapturedReads::of` calls `LocalDefinitions` for each closure (7.03M and 13.08M at depth 160), and `BoundLocals` is still built for each kept call (23.12M on the kept shape).

## Corpus

Ownership instructions fall by 0.7% to 2.4% on eleven of the twelve corpus entries, led by `deep_nesting` (83.90M to 81.86M). `empty_program` does not change (0.05M).

## Checks

- `emit` gives the same standard output, standard error and exit code before and after on 4,491 files: the top-level fixtures of `check`, `emit`, `run`, `corpus`, `loans` and `lint`, the examples, and the depth-40 shapes. 2,715 of them emit without an error.
- The 417 ownership unit tests, `loan_fixtures`, `cargo fmt --all --check` and `cargo xtask prepush` pass.
- Not run: the heavy tests, the CRAP forecast and mutants, which need a pull request. The first two commits were not compiled on their own.

## Risk

`OuterUses` and `DefinitionRanges` key a closure by its address, as `LocalDefinitions` does. Each lives only inside a pass that borrows the program without changing it, so no address can be reused.
