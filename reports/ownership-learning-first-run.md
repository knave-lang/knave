# Option B's verdicts on its changed fixtures

Roadmap item rm-8f89, from decision rm-3c68. It follows report 359 on rm-8269, `reports/ownership-check-reruns.md` in commit `260223284`.

## Question

Option B runs only a learning ownership check on a first check run that another run follows, and skips the check on a middle run. Report 359 found that B changes four fixture verdicts. Are B's four verdicts the correct ones, and should B be built?

## Recommendation

**Do not build B.** Its verdicts on the four fixtures are all correct, and today's are wrong. But on current `main` (`d0f789099`) B also accepts programs that rustc rejects, and it changes 33 snapshots, not four.

**Get the four correct verdicts from rm-ef44 instead.** That open item keeps the full first check and holds its refusals until the pinned runs confirm them. It saves no instructions.

## The four fixtures

I built B on `main`, emitted Rust for each accepted program, and compiled that Rust with rustc 1.95.0.

| Fixture | Today | B | rustc on B's Rust | Correct |
| --- | --- | --- | --- | --- |
| `check/field_read_refused_held_let_bound_read.knv` | `L0510` | accepted | compiles, prints `1` and `2` | B |
| `check/field_read_refused_held_box_let_return.knv` | `L0510` | accepted | compiles, prints `1` and `2` | B |
| `run/field_trait_held_literal_let.knv` | `L0510` | accepted | compiles, prints `1` | B |
| `check/aliased_change_of_copy.knv` | one `L0516` | three `L0516` | not emitted | B |

### The three `L0510` refusals

Each program returns `(:v b)`, where `b` is a local `(box t)`. The first run judges the read while `t` is open, so it sees a borrow of `b`. A later run fixes `t` as `int`, and the read copies. B emits this for the second fixture:

```rust
fn f<A: field_traits::HasA>(x: &A) -> i64 {
    let b: Box2<i64> = make_box(field_traits::HasA::a(x));
    b.v
}
```

No borrow leaves the function, so the rule for `L0510` in `docs/language/loans.md` does not apply. Today also accepts the literal program once its type is written, as `(let ((b (box int)) (->box 1)) (:v b))`. A written type that inference would find anyway should not change the verdict.

B still refuses the read where it is a real borrow. With the same `box`, each of these stays `L0510`: a `string` field, a call with a `string`, a written `(ref (:v b))`, and a function called with both an `int` and a text.

### The three `L0516` reports

`docs/language/arguments.md` states the rule:

> One place given to two arguments that a call changes, or to a changed argument and a field inside it, is an error, `L0516`, with a label on each argument, for every type: `(swap! count count)` would hand Rust two `mut` borrows of `count`.

| Call | Under the rule | Today | B |
| --- | --- | --- | --- |
| `(swap! count count)` | error, and the rule's own example | silent | `L0516` |
| `(swap! (:x corner) (:y corner))` | allowed, two different fields | silent | silent |
| `(swap! (:x corner) (:x corner))` | error, one place twice | silent | `L0516` |
| `(reset-both! corner (:x corner))` | error, a field inside a changed argument | `L0516` | `L0516` |

**Three is correct.** The same four calls written in Rust give three `E0499` errors, on the same three calls.

Today hides two errors rather than missing them. The first run stops on `reset-both!`, whose parameter types are known, before a later run types `swap!`. With the `reset-both!` call removed, today reports the other two. So the user fixes one error and then meets two more.

## What else B changes on current `main`

Report 359 measured B at `cfa7e3bba`. Since then, `main` has started to carry `L0512` and `L0520` reports from the first run to the end (`src/check/carried_errors.rs`). A later run can miss an error that the first run finds, so the first run is now read for errors too. B drops them.

The `Heavy tests` workflow ran the prototype on every `check`, `run` and `emit` fixture:

| Stage | Changed snapshots |
| --- | --- |
| `check` | 32 |
| `run` | 1 |
| `emit` | 0 |

The `run` and `emit` counts come from the final prototype, `23fa505bd`. The `check` count comes from the commit before it, `1a1731e5b`, because the last `check` run never left the queue. The final commit only keeps carried errors across a skipped middle run. I ran the same 32 `check` fixtures on it locally, and all 32 still change. It could change others that I did not run.

Four of the 33 are the fixtures above. The other 29 are `check` fixtures.

### Programs that B accepts and rustc rejects

**`check/returned_closure_keeps_a_closure_parameter_of_inferred_text.knv` is `L0520` today and accepted under B.** rustc rejects B's Rust with `lifetime may not live long enough`:

```rust
let show = move |shown: &str| shower(shown);
```

**`check/closure_given_by_another_form.knv` loses one of its two errors.** The function `from-a-call` alone is `L0512` today and accepted under B, and rustc rejects B's Rust with `E0277`:

```lisp
(defn identity (value) value)

(defn main ()
  (local own (str "z"))
  (local from-a-call
    (identity (fn ((s (ref str))) s)))
  (println (from-a-call (as-str own))))
```

Decision rm-d936 says that rustc rejecting the emitted Rust is always a bug. These two alone rule B out.

### Worse reports

- `returned_pair_keeps_two_copies_of_an_inferred_text` changes from two `L0520` to an `L0404` that says `str` does not implement `copy`.
- `returned_closure_borrows_a_temporary_that_an_if_chooses` changes from `L0510` to an `L0401` inside another function.
- `closure_argument_errors_of_several_check_runs` reports one error instead of four.

### One more false refusal that B removes

In `closure_lends_to_a_closure_it_cannot_trace`, the functions `a-part-beside-a-literal` and `a-part-through-two-closures` are `L0512` today. B accepts each alone, and rustc compiles and runs both. I did not judge the remaining fixtures one by one, because the two rustc rejections already decide the question.

## The saving on current `main`

Whole `emit` in millions of instructions, under callgrind, with one compiler binary in three modes:

| Entry | Today | A | B | B beyond A |
| --- | --- | --- | --- | --- |
| `evaluator` | 302.3 | 295.7 | 289.2 | 6.5 (2.1%) |
| `literal_inference` | 723.2 | 723.2 | 706.0 | 17.2 (2.4%) |
| `call_chain` | 1055.1 | 1027.8 | 1003.9 | 23.9 (2.3%) |
| `warehouse` | 215.1 | 215.1 | 208.9 | 6.2 (2.9%) |

A repaired B would have to keep the passes that find `L0512` and `L0520` on the first run. Those read the result of `LoanConflicts`, the most expensive pass that B skips: 19.5M over the two runs of `literal_inference`, so about 9.7M of B's 17.2M. A repaired B would save less than half of what B saves.

## What this means for other items

- **rm-ef44** should name the four fixtures above in its criteria. It must also keep `returned_closure_keeps_a_closure_parameter_of_inferred_text` and the `from-a-call` program refused, because their pinned runs miss the error.
- **rm-bbfc** contains option A, with the criterion that no snapshot changes. On current `main`, A changes `closure_argument_errors_of_several_check_runs`: only the middle run finds the `L0512` at `19:35`, and A skips that run. A also saves less than its criterion asks: 2.2% on `evaluator` and 2.6% on `call_chain`, not 7%. My figures are local, and the criterion names CI's.
- **A bug on `main` today, found on the way.** With its types written, the first program above passes `knave check`, and rustc rejects it with the same lifetime error:

  ```lisp
  (defn shower ((value str))
    (fn () (println value)))

  (defn mk ((name str))
    (let (show (fn ((shown str)) (shower shown)))
      (show name)))

  (defn main () ((mk "Leaf")))
  ```

  The full check misses `L0520` once the types are known, and only the open first run catches it. Fixing this would close one of B's two gaps.

## Prototype

The prototype is in this branch's history, up to commit `23fa505bd`, and is reverted after it. `KNAVE_CHECK_OPTION` picks `today`, `a` or `b`, and `b` is the default. On the first run B skips `PlaceArguments`, `AliasedChanges`, `ReturnedClosureUses`, `StoredClosures`, `ReturnedBorrows`, `OwnershipNeeds`, `LoanConflicts`, `ClosureArguments`, `KeptTemporaries` and `DeferredTemporaries`, and ignores what `ArmClosures` finds. It keeps `record_regions`, which report 359's B skipped, because `main` now runs it before the move checker. If the learning check reports an error, the full check runs.
