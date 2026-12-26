# RFC 0105: An added shared borrow over a reference in a function value

**Status:** Proposed
**Date:** 2026-12-26

Every "today" output below comes from `knave` built from `main` at `6caac91dc`. Every "proposed" output comes from a prototype on that commit, which is not part of this change.

## Problem

A function value of type `(fn ((ref (ref str)) (ref str)) (ref str))` is refused where `(fn ((ref str) (ref str)) (ref str))` is expected:

```lisp
(defn pick (x y)
  (println x)
  (println (= (ref x) (ref y)))
  y)

(defn apply-two (f a b) (f a b))

(defn main ()
  (local name (str "Leaf"))
  (println (apply-two pick (as-str name) (as-str name)))
  (println (apply-two pick 1 2)))
```

```text
error[L0507]: mismatched function type
   = note: no adjustment makes parameter 1 match
```

`pick` borrows `x` and returns `y`, so it emits `fn pick<A>(x: &A, y: A) -> A`. At this use `A` is `&str`, and the function takes `&&str` where the caller has `&str`. The second use, with integers, compiles. A direct call also compiles, because the compiler writes the borrow there: `pick(&name.as_str(), name.as_str())`.

Decision rm-12aa chose to accept the function value. An earlier experiment let `ParameterAdjustments::added_borrow` return `Borrow::Shared` for a reference and failed in two ways:

- **It emitted no `&`.** `Borrow::Shared` on a value that is already a reference means "pass this reference". `TypedArgument::lends_its_value` states that rule, and emission, the loan checks and `EmittedArgument` follow it.
- **The fixture `generic_function_value_bound_reversed` reported `L0401` inside `pick` in place of `L0507`.** The section "The reversed fixture" shows that this error has another cause.

## Options

### A. Write the layer as a borrow expression (recommended)

The typed program already has a form for one more borrow of a reference: a `TypedExprKind::Borrow` node around the argument, with `Borrow::None` as the argument's adjustment. A written `(ref x)` has this form, and `TypedArgument::write_shared_borrow` builds it for a direct call.

**The new borrow kind is `Adjustment::SharedLayer`.** It exists only in `src/ownership/parameter_adjustments.rs` and is lowered to that form when the wrapper is built.

| Stage | What happens |
| --- | --- |
| Ownership rewrite | `ParameterAdjustments` returns `SharedLayer` when the function's parameter is `(ref t)` and the expected parameter is the reference `t`. `FunctionValueModes::wrap_value` then calls `write_shared_borrow` on the wrapper's argument. |
| Loans | No change. The borrow expression is a loan of the wrapper's parameter, as a written `(ref x)` is. |
| Emission | No change to arguments. The borrow expression emits `&argument`. |

One layer is enough. A parameter gets the layer when ownership infers that the function borrows it, and that inference adds one borrow. A signature that writes `(ref (ref str))` is matched by the type checker before this stage.

A `mut` layer stays `L0507`. The wrapper would change its own copy of the reference, and the caller would not see the change.

### B. Add a variant to `Borrow`

`Borrow::SharedLayer` would mean "borrow this value even if it is a reference". 63 files under `src/` name a variant of `Borrow`. Each one that handles `Borrow::Shared` would need a decision for the new variant, and a missed one fails as the experiment did. The variant would also give one meaning two representations, because a direct call already uses the borrow expression.

### C. Make `Borrow::Shared` add the layer

`Borrow::Shared` on a reference would emit `&`. Every call that passes a reference to a `ref` parameter uses that adjustment today and relies on no `&`.

## Recommendation

Option A. It gives the function value the same representation as the direct call, and the stages after the rewrite already handle it.

### The emitted Rust

`generic_function_value_bound_twice`, the program above, prints `Leaf`, `true`, `Leaf`, `1`, `false`, `2` and emits:

```rust
fn pick<A: std::fmt::Display + PartialEq>(x: &A, y: A) -> A {
    println!("{}", x);
    println!("{}", *x == y);
    y
}

apply_two(
    |argument: &str, argument_2: &str| pick(&argument, argument_2),
    name.as_str(),
    name.as_str()
)
```

With the parameters of `pick` reversed and the second use, `(apply-two pick 1 2)`, kept, the layer goes on the other argument:

```rust
fn pick<A: std::fmt::Display + PartialEq>(y: A, x: &A) -> A

apply_two(
    |argument: &str, argument_2: &str| pick(argument, &argument_2),
    name.as_str(),
    name.as_str()
)
```

### The reversed fixture

`generic_function_value_bound_reversed` has no second use, and that changes its result. `CheckRuns` first checks `pick` as a generic function. When ownership accepts that run, it checks again with `pick` pinned to its only use, where `x` and `y` are both `(ref str)`. The pinned function needs no wrapper.

**The pinned run fails for a reason that has nothing to do with function values.** This program reports the same `L0401` today:

```lisp
(defn main ()
  (local x "a")
  (local y "b")
  (println (= (ref x) (ref y))))
```

```text
error[L0401]: mismatched types
4 |   (println (= (ref x) (ref y))))
  |                       ^^^^^^^ expected `(ref str)`, found `(ref (ref str))`
```

A direct call `(pick (as-str name) (as-str name))` as the only use reports it too. `L0507` stopped the first run and hid the error. "Shared parameters" in `docs/language.md` says that the compiler first tries the arguments as written, and `partial-eq` holds for a reference to any type that has it, so the program should compile.

The fixture emits no wrapper once that error is fixed. With `(= x y)` in place of `(= (ref x) (ref y))`, which avoids the error, it emits this Rust today:

```rust
fn pick<'a>(y: &'a str, x: &str) -> &'a str

apply_two(pick, name.as_str(), name.as_str())
```

### A caller that is used once

Some programs still fail after this design, with `L0401` in place of `L0507`. They pass a generic function to a caller that has one use, such as this one:

```lisp
(defn pick (x y)
  (println (= (ref x) (ref y)))
  y)

(defn main ()
  (local name (str "Leaf"))
  (println (apply-two pick (as-str name) (as-str name)))
  (println (pick 1 2)))
```

```text
error[L0401]: mismatched types
  |   (println (apply-two pick (as-str name) (as-str name)))
  |                       ^^^^ expected `(ref str)`, found `str`
```

The second run pins `apply-two` to `(ref str)`, and the checker then takes `str` for the type parameter of `pick`. The added layer does not cause this error: a `pick` whose body is `(println "a") y` takes both parameters by value and reports the same `L0401` today. Two uses of `apply-two` avoid it.

### The guard

The added layer borrows the wrapper's own parameter, so it ends when the wrapper returns. A result that borrows from it cannot leave the wrapper:

```lisp
(defn keep (x y)
  (println (= (ref x) (ref y)))
  (pair (ref x) y))

(defn main ()
  (local name (str "Leaf"))
  (let (f keep)
    (println (first (f (as-str name) (as-str name)))))
  (println (first (keep 1 2))))
```

`keep` emits `fn keep<A: PartialEq>(x: &A, y: A) -> (&A, A)`. Without a guard, the wrapper `keep(&argument, argument_2)` reaches rustc and fails with `E0515`.

**The guard refuses a wrapper when the wrapped function's result is tied to a parameter that takes an added layer.** It asks the questions that the compiler already asks for a parameter the wrapper owns:

| The result | The question | The error |
| --- | --- | --- |
| holds the borrow, as `(pair (ref x) y)` | Does `ResultTies` give the position the tie `Lent` or `LentOutermost`? | `L0510` at the function value |
| is a closure that keeps the borrow, as `(fn () (= (ref x) (ref z)))` | Does `ResultRegions::kept` hold the parameter? | `L0520` at the function value |

```text
error[L0510]: cannot return a borrow of a local value
  |   (let (f keep)
  |           ^^^^ this function's result borrows its parameter itself, and that borrow ends with the call
  = help: return an owned value with `(clone ...)`, or capture the value instead of passing it
```

The guard reads the ties of the function's generic signature, so it separates the layer from the reference beneath it. `pick` returns an `A`, which holds the caller's `&str` and not the layer, and is accepted. A function that returns `(clone x)` in one branch and `y` in the other is accepted too.

Three places look right for the guard and are not:

- **`ReturnedBorrows`** treats a call as a borrow of a local only when every argument that can reach the result is one. The second argument of `keep` is not, so it misses `keep`.
- **`EscapingLoans`** finds `keep` but walks only functions. It misses a wrapper in a top-level `def`, as `(def c (->chooser :run keep))`.
- **`ParameterAdjustments`** runs before the regions are recorded, so the ties are not known there.

The check therefore runs after `OwnershipChecker::record_regions` and walks every definition of the user's program. `KeptTemporaries` makes the `L0520` decision, because it already does so for owned parameters.

### A wrapper bound by `let`

A wrapper bound by `let` writes `'static` on a reference parameter that reaches its result. This fails in rustc today, with no added layer:

```lisp
(defn pk (x y z)
  (println (= (ref x) (ref y)))
  (println y)
  z)

(defn main ()
  (local name (str "Leaf"))
  (let (f pk) (println (f 1 2 (as-str name))))
  (println (pk "a" "b" 2)))
```

```rust
let f = |argument: i64, argument_2: i64, argument_3: &'static str| {
    pk(&argument, &argument_2, argument_3)
};
```

```text
error[E0597]: `name` does not live long enough
```

The added layer makes more programs reach this failure: `(let (f pick) (f (as-str name) (as-str name)))` would change from `L0507` to `E0597`. The build must therefore fix it. A wrapper bound by `let` leaves out the type of each reference parameter, and rustc infers one lifetime:

```rust
let f = |argument, argument_2| pick(&argument, argument_2);
```

Rust can infer the type because the wrapper only passes the parameter on. A parameter that is not a reference keeps its type, because an integer literal would otherwise become `i32`.

### Evidence

The tests ran with the prototype on every unit test of the `knave` crate and on the `check`, `emit` and `run` fixtures whose names contain `function_value`, `generic_passed`, `held_view`, `returned_closure` or `kept`: 153, 28 and 128 fixtures. The other fixtures of those stages and `tests/cli.rs` did not run. These are the only results that changed:

- `generic_function_value_bound_twice` passes `knave check`, and `generic_function_value_bound_reversed` reports the `L0401` above.
- The unit test `missing_borrows_are_not_added_to_a_reference` fails, because it pins the old rule.

The prototype also ran each of these programs with the expected result:

| Program | Result |
| --- | --- |
| `pick` passed to `apply-two`, with the layer on either parameter | runs |
| `pick` in a struct field of type `(fn ((ref str) (ref str)) (ref str))`, in a local and in a top-level `def` | runs |
| `pick` bound by `let` and called with borrows of two locals | runs |
| a function that returns `(clone x)` in one branch and `y` in the other | runs |
| a function that returns `(let (z y) (fn () z))`, bound by `let` | runs |
| `keep` bound by `let`, in a struct field and in a top-level `def` | `L0510` |
| a function that returns a closure over `x` | `L0520` |

### Build items

**1. `=` accepts two written borrows of references.** This is a new item, and item 3 waits for it. Without it, `generic_function_value_bound_reversed` changes from `L0507` to an `L0401` about code that is correct.

- A run fixture compares `(= (ref x) (ref y))` for two `(ref str)` locals and for two `(ref (vec int))` locals, and prints the results.
- A run fixture calls the `pick` of this RFC once, directly, with two `(ref str)` values, and runs.
- `(< (ref x) (ref y))` for two `(ref str)` locals runs in the same fixture.

**2. A caller pinned to one use accepts a generic function value.** This is a new item. Item 3 does not wait for it, because the error exists today without an added layer.

- A run fixture passes a `pick` that takes both parameters by value to an `apply-two` with one use, calls `(pick 1 2)` directly, and runs.
- The same fixture passes the `pick` of "A caller that is used once" after item 3 lands. Whichever item lands second adds that case.

**3. A function value takes one more shared borrow.** This is item rm-bf90.

- A run fixture passes a function value of type `(fn ((ref (ref str)) (ref str)) ...)` where `(fn ((ref str) (ref str)) ...)` is expected, with no `L0507`, and runs. This is criterion 1 of rm-cae2. The program is `generic_function_value_bound_twice`, which moves from `check` to `run`.
- An emit fixture shows `|argument: &str, argument_2: &str| pick(&argument, argument_2)`, and `pick(argument, &argument_2)` for the reversed parameters with two uses.
- `generic_function_value_bound_reversed` moves to `run`, and its emitted Rust passes `pick` with no wrapper.
- Check fixtures report `L0510` once at the function value for `keep` bound by `let`, in a struct field and in a top-level `def`. No fixture reaches rustc.
- A check fixture reports `L0520` once at the function value for a function that returns a closure over the borrowed parameter.
- Run fixtures accept a function that returns `(clone x)` in one branch and `y` in the other, and one that returns `(let (z y) (fn () z))`.
- A run fixture binds `pick` by `let` and calls it with borrows of locals, and one does the same with the `pk` of this RFC.
- A check fixture keeps `L0507` for a function that changes a parameter whose type is a reference.
- `docs/language.md` states the rule, as the next section gives it.

### What the build changes in `docs/language.md`

"Function values" gains this text after "If no adjustment makes a parameter match, the compiler reports a mismatched function type and names the parameter.":

> A parameter that the function borrows takes one more shared borrow when the expected parameter is already a reference, so `pick` of type `(fn ((ref (ref str)) (ref str)) (ref str))` fits `(fn ((ref str) (ref str)) (ref str))` and emits `|argument: &str, argument_2: &str| pick(&argument, argument_2)`. That borrow ends with the call, so a function whose result holds it is `L0510`, and one whose returned closure keeps it is `L0520`.

## Decision

The project owner has not decided yet.

## Rejected options and why

This RFC proposes to reject these options:

- **Add a variant to `Borrow`:** each stage would need to learn a second representation of a borrow that a direct call already writes as an expression.
- **Make `Borrow::Shared` add the layer:** it changes what every call that passes a reference emits.
- **Keep `L0507` for a result tied to the layer:** a wrapper that owns its parameter already reports `L0510` or `L0520` for the same mistake, and those errors name the cause.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership)
