# Closure-kind analysis and closure nesting depth

Roadmap item rm-cbdb, from rslisp item 248 (follow-up of item 223).

## Question

`ClosureKinds` in `src/ownership/kinds.rs` infers whether each closure is `Fn`, `FnMut` or `FnOnce`. Research on deep ownership found four costs that grow faster than the closure nesting depth:

1. `ClosureKinds::lambda_requirements` walked each lambda's whole subtree, nested lambdas included.
2. A closure that bound a function kept no reusable capture report, so each enclosing closure scanned it again. A chain of such closures was cubic.
3. `LocalDefinitions` copied each closure's set of bindings into the set of every closure around it.
4. A reusable report was kept for every outermost lambda, though nothing reads it.

Can each be removed without changing what the compiler accepts or emits?

## Result

All four are removed by the three commits on this branch. The closure-kind analysis now grows linearly with nesting depth on every shape measured. No `emit` output, standard error or exit code changed on any of 2,809 fixtures.

The ownership check as a whole is linear on closures that take a parameter and are applied in place, which is the shape of the `closures` function in the `deep_nesting` corpus entry. On closures passed to a function, and on a chain of closures that each bind a function, the rest of the ownership check is still quadratic, mostly in `LoanConflicts::check`. That pass is outside this item.

## Changes

- **Walk each definition once to infer closure parameter kinds.** `requirements` walks each outermost lambda once. A `ParameterScope` holds the parameters of every enclosing lambda and the depth of the lambda that owns each one, so a call inside a nested lambda still requires the nested lambda's kind of the parameter. When the walk leaves a lambda, it settles that lambda's parameter kinds and drops their uses, so no enclosing repeat counts them again.
- **Scan each nested closure once, inside its enclosing closure.** `patch_expression` scans only outermost lambdas. Each lambda met inside one is scanned in place, and its report is kept in `NestedReports` until the patch walk writes it to the lambda. No report is kept for an outermost lambda. A nested closure is now scanned after the closures its enclosing closure bound before it, so it reads their kinds in the same pass of the fixed point instead of the next one.
- **Tell a closure's own bindings by depth.** `BindingDepths` records the closure depth of each binding once per program. By lexical scope, a closure owns a binding it reads exactly when the binding sits at the closure's depth or deeper. This replaces the per-closure binding sets in `ClosureKinds`. Other passes still use `LocalDefinitions`.

## Measurements

Measured with callgrind on the compiler built with the benchmark profile of `cargo xtask bench measure`, running `emit`. Counts are local; CI's counts differ. "Ownership" is the inclusive cost of `OwnershipChecker::check`. "Closure kinds" sums the inclusive cost of each `ClosureKinds` and `BindingDepths` function that `OwnershipChecker::findings` calls. "Loan conflicts" is `LoanConflicts::check`.

The three shapes, at depth N:

- **applied**: N closures, each taking `x` and applied in place to `x`, the innermost printing `x`.
- **nested**: N closures, each passed to `(defn run (f) (f))`, the innermost printing a captured local.
- **binding**: N closures, each binding the next closure with `local` and calling it, the innermost printing a captured local.

| Shape | Depth | Ownership before | Ownership after | Closure kinds before | Closure kinds after | Loan conflicts after |
| --- | --- | --- | --- | --- | --- | --- |
| applied | 40 | 3.76M | 2.00M | 2.33M | 0.59M | 0.30M |
| applied | 80 | 10.86M | 3.96M | 8.02M | 1.18M | 0.57M |
| applied | 160 | 35.14M | 8.00M | 29.48M | 2.45M | 1.13M |
| nested | 40 | 10.43M | 7.75M | 3.64M | 0.97M | 3.52M |
| nested | 80 | 33.03M | 22.59M | 12.21M | 1.88M | 12.29M |
| nested | 160 | 115.30M | 74.66M | 44.37M | 3.72M | 46.00M |
| binding | 40 | 15.58M | 5.85M | 10.22M | 0.52M | 3.74M |
| binding | 80 | 79.53M | 23.77M | 56.71M | 1.03M | 18.56M |
| binding | 160 | 466.83M | 120.72M | 347.58M | 2.03M | 106.05M |

Callgrind folds recursive calls into cycles, so the "before" closure-kind figures can undercount. Before the change, `ClosureKinds::requirements` alone spent 40.91M on nested at depth 160 and 315.80M on binding at depth 160. After it, 0.55M and 0.60M.

Corpus entries, ownership instructions:

| Entry | Before | After |
| --- | --- | --- |
| `deep_nesting` | 147.09M | 89.50M |
| `call_chain` | 245.62M | 237.92M |
| `macro_heavy` | 132.68M | 126.47M |
| `literal_inference` | 117.96M | 115.05M |
| `evaluator` | 77.78M | 76.09M |

## Output check

The compiler before and after the change ran `emit` on each top-level `.knv` file of `tests/fixtures/check`, `emit`, `run`, `corpus`, `loans` and `lint`: 2,809 files. Standard output, standard error and exit code matched on every file, as did the emitted Rust of the nine generated programs.

## Left for later

The ownership check is still quadratic on the nested and binding shapes outside `ClosureKinds`:

- `LoanConflicts::check` spends 46.00M on nested at depth 160 and 106.05M on binding at depth 160. `ExpressionWalk::place_root` and the `LocalDefinitions::of` call in `ClosureCaptures` grow fastest.
- `KeptTemporaries::walk`, `BoundLocals::collect` and `CaptureUses::collect` grow faster than linearly on nested, at about 17M, 17M and 13M at depth 160.

Making the whole ownership check linear on these shapes needs a new item for those passes.
