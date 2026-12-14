# A per-function rule for viewed text parameters

Roadmap item rm-456f, from decision rm-896f on rm-4bde.

## Question

`TextRewrite` turns a parameter that ownership makes `(ref string)` into `&str` when the whole-program text solver decides it may. Decision rm-896f found that this decision cannot cost less than about 6% of check on programs that lend text, because the solver reads the text that reaches each parameter from its callers. Can each function decide its own parameters from its body alone? What changes on the fixtures and the corpus, what does check cost, and what does RFC 0078 need to say?

## Recommendation

**Adopt the per-function rule.** On the 2,623 fixture and corpus programs it changes no diagnostic and no exit code, views every parameter the shipped rule views, and views 19 more. They are 10 distinct parameters, because `emit` and `run` repeat two programs. The 5 programs whose emitted Rust changes compile and print the same output. No emitted Rust gets worse. Check on `evaluator` and `warehouse` drops by 4.89% and 5.94%.

The rule also restores what RFC 0078 decision 1(f) states and `docs/language.md` already describes: a read-only parameter is never changed by its callers. The shipped solver departs from that in one place, below.

## The rule

A parameter that ownership makes `(ref string)` takes `&str` when its function's body, read alone, only hands it to prelude and `rust` forms, directly or through such a form's result. At each such form, the form must not need owned text or a reference to owned text at that position, as `clone` and `as-str` do, and no other argument of the same call may fill the parameter's type variable with owned or lent text. The parameter stays `&String` when the body passes it to a function's parameter, binds it to a local, returns it, stores it, or captures it in an option or a collection. Each called function's signature, each field's declared type and each global's type count as written or inferred. Nothing from the function's callers counts.

## How the shipped rule reads callers

`ViewedParameters::decided` views a lent parameter when three things hold. Its text must stay inside the calls that receive it (`EscapingParameters`). No refusal may start at it (`TextRefusals::refused_parameters`). The decision table must call it a view. The first check only looks forward and stays inside the body. The other two read facts that reach from anywhere in the program:

- **A tied parameter.** When the body passes the parameter at a type variable, `ClassRole::Parameter { tied }` reads that variable's facts. The parameter's callers pour their text through it into the variable. A caller passing owned text adds O, and `Representation::of_tied_parameter` makes the parameter `&String` when O holds. RFC 0078 says such a caller adds L, which does not decide the view. Every difference below comes from this one point.
- **Facts at call-local slots.** A variable or argument slot also receives text from other arguments, such as the result of another function or a field read. Their facts depend on that function's body and its callers, and on every store into the field. That is the backward cone that makes the walk span the program.

The per-function rule replaces both with what the body and the signatures it names show. A callee's result, a global and a field give the text their emitted type holds: `String` is owned, `&String` is lent, `&str` is a view. A caller gives nothing. Owned or lent text that the body itself brings to a tied variable keeps the parameter `&String`. It must count lent text as well as owned, because no view node exists yet: `(< target (:file p))` needs `*target < p.file`. Viewing `target` gives `target < p.file`, which is `E0308`, since Rust has no `PartialOrd<String> for &str`.

## Prototype

Commit `346038bcb` on the local branch `design-rm-456f-prototype`, behind `KNAVE_VIEW_RULE=function`. It is not for merge.

- `TextWalk::of_function` walks one function. It still lists every struct and enum, so their written views stay required.
- `TextWalk::seed_boundaries` pours the text of each slot's emitted type into each callee result, global and field slot that the walk reached.
- `TextDecisions::viewed_per_function` runs `ViewedParameters::decided_within(ClassScope::Whole)` on each walked function. Only functions with a lent parameter are walked.
- `Representation::of_tied_parameter` counts lent text at the variable as owned text.

The prototype's first version left out the last point and broke `borrowed_parameter_beside_a_field` with the `E0308` above. That is the only rustc failure either version met.

## What changes

Each program was emitted under both rules. The programs were every top-level file of `tests/fixtures/emit`, `run` and `check`, and every corpus entry. The comparison covered the emitted Rust, standard error, the exit code and each lent parameter's decision. The decision taken is the last check run's. Each program whose emitted Rust changed was built, and run fixtures were run against their snapshots.

| Programs | Count | With a `(ref string)` parameter | Such parameters |
| --- | --- | --- | --- |
| `emit` | 516 | 10 | 21 |
| `run` | 895 | 30 | 46 |
| `check` | 1,201 | 5 | 6 |
| corpus | 11 | 2 | 5 |

Of the 78 parameters, the shipped rule views 12 and the per-function rule views 31. No parameter goes from `&str` back to `&String`.

**Corpus.** No change. `evaluator/machine` has `look-up`'s `name`, `apply-operator`'s `operator` and `apply-function`'s `function`. `warehouse/book` has `find-item`'s `sku` and `quantity-of`'s `sku`. All five pass the parameter to `as-str` and stay `&String` under both rules. `find-item` also clones it.

**Parameters whose view changes**, all from `&String` to `&str`:

| Program | Function | Parameter | Use that the shipped rule reads through callers |
| --- | --- | --- | --- |
| `emit` and `run` `borrowed_parameter_beside_a_field` | `holds?` | `target` | `(= (:file p) target)` in a closure |
| same | `names?` | `target` | `(= (:file p) target)` |
| same | `reversed?` | `target` | `(= target (:file p))` |
| same | `first-is?` | `target` | `(= (at names 0) target)` |
| same | `tag-first?` | `target` | `(= target (at (:tags p) 0))` |
| same | `any-tag?` | `target` | `(= (at (:tags p) 0) target)` in a closure |
| same | `retitle!` | `target` | `(= (:file p) target)` after a `set!` |
| same | `reversed-owned?` | `target` | `(equals-owned target (:file p))` |
| `emit` and `run` `borrowed_view_in_a_pinned_check` | `tagged?` | `target` | `(= target (at (:tags p) 0))` in a closure |
| `run` `field_read_inferred_eq_read_param` | `named?` | `n` | `(= (:name x) n)` through a field trait |

Each changed use is an equality whose two sides take separate type variables, `a` and `b` of `partial-eq`. So nothing in the body ties the parameter to the owned side. Only the callers' owned arguments, poured through the parameter, put O on its variable. `before?`, with `(< target (:file p))`, stays `&String` under both rules: `<` gives both sides one variable, and the field read brings lent text to it.

**Emitted Rust.** Five programs change. In each, the signature takes `&str` and the comparison drops its `*`: `p.file == *target` becomes `p.file == target`, and `*target == p.tags[0]` becomes `target == p.tags[0]`. In `named?` only the signature changes. All five build. The three `run` fixtures print exactly their snapshots' output. These snapshots would change:

- `stages__emit_fixtures@borrowed_parameter_beside_a_field.knv.snap`
- `stages__emit_fixtures@borrowed_view_in_a_pinned_check.knv.snap`

No `run` snapshot changes, because those record the run's output.

**Check outcomes.** No program starts or stops compiling. Every program's diagnostics and exit code are the same under both rules.

**No emitted Rust gets worse.** Every change removes a `&String` from a signature and a `*` from a comparison.

**Cases the fixtures do not reach.** Two probes outside the fixtures compile and print the same output under both rules.

- A `(ref string)` function passed as a value, `(sum (map (iter names) size))`, is viewed under the per-function rule. Its call already goes through the wrapper `|argument: &String| size(argument)`, so `&String` meets `&str` by deref coercion. The shipped rule and `docs/language.md` keep such a parameter `&String`.
- A comparison against a callee's `&String` result, `(< target (label-of p))`, is viewed under the per-function rule. The shipped rule keeps it `&String` because the caller passes owned text. `target < label_of(p)` compiles, because both sides are references.

## Cost

Measured with `cargo xtask bench measure` on `main` at `b6822b834` and on the prototype with the rule always on. A third build skips the parameter decisions entirely, to show what the decision costs. The counts are the front end's instructions, measured locally, so CI's counts differ.

Check stage, in instructions:

| Entry | `main` | Per-function rule | No parameter decision |
| --- | --- | --- | --- |
| `evaluator` | 110,914,468 | 105,491,658 (-4.89%) | 104,313,562 |
| `warehouse` | 62,431,851 | 58,722,310 (-5.94%) | 58,415,036 |

What the parameter decision costs over the build that skips it:

| Entry | Shipped rule | Per-function rule |
| --- | --- | --- |
| `evaluator` | 6.60M (+6.33%) | 1.18M (+1.13%) |
| `warehouse` | 4.02M (+6.88%) | 0.31M (+0.53%) |

The other nine entries have no `(ref string)` parameter. Both rules skip them, and their counts move by less than 0.01%. Allocated bytes fall 3.42% on `warehouse`.

The prototype leaves cuts that a build would take. It lists every struct and enum again for each walked function, and it scans every node of each function's graph to seed the boundaries. `evaluator` walks three functions, so listing its structs once should bring its 1.13% under the 1% budget. That is an estimate, not a measurement.

## Proposed amendment

RFC 0078's status line, in the form RFC 0058 uses:

> **Status:** Accepted. Its tied `(ref a)` rule is amended on the day the owner accepts this change: a parameter's callers add no fact to a call's `a` through the parameter, so callers never decide whether a read-only parameter is a view, as decision 1(f) states. Until `TextRewrite` applies every decision (rm-2636), each function decides its own parameters from its body. The body reads each callee's result, each global and each field as the text its emitted type holds. A `(ref string)` parameter stays `&String` when the body brings owned or lent text to a type variable that it shares with the parameter.

`docs/language.md`, in the Adjustment bullet, after "or another function's parameter":

> A parameter shared with another argument through one type variable stays `&String` when that argument is owned or lent text, as in `(< target (:file p))`. The function's callers never decide it.

The rule's list of uses that keep `&String` already matches the per-function rule, except for a parameter of a function passed as a value. The prototype views that parameter, and the call's wrapper meets it. Either keep the stated exception, which the per-function rule can apply by checking whether the function is used as a value, or drop the exception from the sentence. Keeping it changes nothing on the fixtures.

## What the owner decides

One trade, in one decision:

- **For:** check on programs that lend text pays for the walk of the functions with a `(ref string)` parameter, not of the whole program. 19 parameters gain `&str`, no emitted Rust gets worse, and no program changes its outcome. A reader decides each parameter from its function alone.
- **Against:** two emitted snapshots change, against rm-4bde's "no emitted fixture changes", and the RFC needs the status-line amendment above. When rm-2636 applies every decision, fields still read every store in the program under decision 1(d). That walk, and its cost, returns with rm-2636 unless that item restricts it too. This rule removes the cost only for the parameter decision that `TextRewrite` applies today.
