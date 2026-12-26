# RFC 0106: Lend a function parameter that is passed on more than once

**Status:** Proposed
**Date:** 2026-12-26

Every "today" output below comes from a `knave` built from `main` at `d0f789099`. rustc is 1.95.0 with edition 2024.

## Problem

No source form lets a function pass its function parameter on more than once:

```lisp
(defn apply-once (f n) (f n))
(defn each-year (f)
  (loop (i 0)
    (if (< i 3)
      (do (apply-once f i) (recur (+ i 1)))
      (do))))
```

`f` emits as `impl FnMut(i64)`, which is not Copy, so the first pass moves it. `knave check` reports `L0501`. The help of `L0509` suggests `(ref f)`, which fails with `L0506`.

A second failure has the same source. A recursive function that passes a new closure to itself reaches rustc, which RFC 0065 forbids.

| Shape | Today |
| --- | --- |
| two passes in a row, or a pass and then a call | `L0501` |
| a pass in a `loop` | `L0501` |
| a pass, then a tail self-call | `L0501` |
| a pass in a `for-each` lambda | `L0509` |
| a pass that comes back through recursion, more than once | `L0501` |
| a new closure passed around mutual recursion | rustc's recursion limit, `L0604` |
| a new closure passed to a tail self-call | rustc's `E0308` |

Decision rm-c556 settles the direction: infer `FnMut`, lend with `&mut`, and take `&mut dyn FnMut` where the pass comes back through recursion. This RFC states the exact rule.

## Options

### A. Lend each pass that another use follows (recommended)

The rule has three parts.

**1. The lend.** A pass of a function parameter lends it when another use of the parameter can run after the pass. The last use moves it, as today.

- A later use is a call or a pass, in the same body, in a later round of a loop, or in a later run of the lambda that holds the pass.
- A tail self-call that passes the parameter in its own position is not a use, because the loop leaves the parameter alone.
- A lent parameter is at most `FnMut`. It is `Fn` when a callee needs `Fn`.
- An `FnMut` parameter is lent as `&mut f`, and an `Fn` parameter as `&f`.
- An alias, as `(let (g f) ...)`, follows the same rule.
- A parameter with a written `fn-once` type is never lent, because the written kind is exact.

```rust
fn each_year(mut f: impl FnMut(i64)) {
    let mut i: i64 = 0;
    loop {
        if i < 3 {
            apply_once(&mut f, i);
            i += 1;
            continue;
        } else {
            break;
        }
    }
}
```

**2. The trait object.** A function parameter emits as `&mut dyn FnMut`, or as `&dyn Fn` when its kind is `Fn`, when both of these hold:

- Some pass gives it a lent parameter or a new closure. A new closure is a `fn` form, a local bound to one, or the result of a call that returns one.
- That pass is on a cycle: the value can come back, through recursive calls, to a function parameter of the function that makes the pass.

Every other function parameter stays `impl`, so a function that passes its parameter on once around a cycle does not change. The callers borrow their argument, as they do today for a closure bound by `local`: `(tree show 3)` emits `tree(&mut show, 3)`. Inside the function, a pass to another trait object parameter is a plain `f`, which Rust reborrows. A lend to an `impl` parameter is `&mut *f`.

A pass counts only in code that Rust compiles. A pass inside a closure that nothing calls does not make a trait object.

**3. The tail self-call.** A tail self-call stays a Rust loop only when it passes each function parameter in its own position. Otherwise it is a call, because one Rust variable cannot hold two function types. A `recur` to a `defn` follows the same rule.

### B. Lend every pass, the last one included

Two passes in a row would emit `apply_once(&mut f, 1); apply_once(&mut f, 2)`. This is the literal text of decision rm-c556. It fails where the last pass has to give the function away. With `(defn later (f) (fn (n) (f n)))`, a function that passes `f` to `apply-once` and then returns `(later f)` would return a borrow of its own parameter.

### C. Take `&mut impl FnMut` in a recursive function

This keeps static dispatch. It works when the function lends its own parameter, because `&mut F` reborrows. It fails for a new closure, because each round makes a new `F`, and rustc stops at its recursion limit.

### D. Make every parameter on a cycle a trait object

This needs no test for a lend or a new closure. It adds dynamic dispatch to programs that compile today, such as `function_parameter_mutual_recursion`.

## Recommendation

Option A.

### The emitted Rust for each shape

rustc accepted each function below with `-D warnings`, and each ran with a closure that pushes onto a vector.

**A tail self-call.** `(defn walk (f n) (if (> n 0) (do (apply-once f n) (walk f (- n 1))) (do)))`:

```rust
fn walk(mut f: impl FnMut(i64), mut n: i64) {
    loop {
        if n > 0 {
            apply_once(&mut f, n);
            n -= 1;
            continue;
        } else {
            return;
        }
    }
}
```

**A `for-each` lambda.** `(defn each-year (f) (for-each (vec 1 2 3) (fn (year) (apply-once f year))))`:

```rust
fn each_year(mut f: impl FnMut(&i64)) {
    vec![1_i64, 2_i64, 3_i64]
        .iter()
        .for_each(|year: &i64| apply_once(&mut f, *year))
}
```

**Mutual recursion that lends.** `ping` calls `(pong f (- n 1))` in a `loop`, and `pong` calls `(ping f (- n 1))` once. Only `pong` receives a lent parameter, so only `pong` takes a trait object:

```rust
fn ping(mut f: impl FnMut(i64), n: i64) {
    f(n);
    let mut i: i64 = 0;
    loop {
        if i < n {
            pong(&mut f, n - 1);
            i += 1;
            continue;
        } else {
            break;
        }
    }
}

fn pong(f: &mut dyn FnMut(i64), n: i64) {
    if n > 0 {
        ping(f, n - 1)
    }
}
```

With `pong(f: impl FnMut(i64), n: i64)`, rustc stops at `ping::<&mut &mut &mut ...>`.

**A new closure around mutual recursion.** `ping` calls `(pong (fn (x) (f x)) (- n 1))`:

```rust
fn ping(mut f: impl FnMut(i64), n: i64) {
    f(n);
    if n > 0 {
        pong(&mut |x: i64| f(x), n - 1)
    }
}

fn pong(f: &mut dyn FnMut(i64), n: i64) {
    if n > 0 {
        ping(f, n - 1)
    }
}
```

**A new closure in a tail self-call.** `(ping (fn (x) (f (+ x 1))) (- n 1))` is a call, not a loop:

```rust
fn ping(f: &mut dyn FnMut(i64), n: i64) {
    f(n);
    if n > 0 {
        ping(&mut |x: i64| f(x + 1), n - 1)
    }
}
```

A loop would emit `f = &mut |x: i64| f(x + 1)`, which is rustc's `E0716`.

**Recursion that lends twice.** `(do (tree f (- n 1)) (f n) (tree f (- n 1)))` keeps its loop for the last call:

```rust
fn tree(f: &mut dyn FnMut(i64), mut n: i64) {
    loop {
        if n > 0 {
            tree(f, n - 1);
            f(n);
            n -= 1;
            continue;
        } else {
            return;
        }
    }
}
```

The same check accepted a recursive tree walk inside a `for-each` lambda, a continuation (`sum-to`), a closure bound by a local, a call that returns a closure, two function parameters that swap, a borrowed argument with a generic result, and the `&dyn Fn` form.

### Which fixtures change

A prototype of part 1 ran `knave check` on all 4,558 top-level fixtures of `check`, `run`, `emit`, `corpus`, `loans`, `text`, `lint` and `agree`. The same run flagged each parameter that part 2 would change.

| Fixture | Today | With the rule |
| --- | --- | --- |
| `check/closure_moves_called_capture` | `L0509` | accepted, and prints `5` |
| `check/helpers_of_a_returned_closure_that_stay` | three `L0501` on `name`, one `L0501` on `size`, one `L0517` | the `L0501` on `size` goes away |

- **`L0506`:** no fixture changes. None of the three fixtures with that code borrows a function parameter.
- **Part 2:** no fixture changes. Three `run` fixtures pass a new closure around a recursion that sits inside a closure nothing calls: `callback_calls_the_parameter_in_a_recursion_that_never_runs`, `callback_passes_the_parameter_on_in_a_recursion_that_never_runs` and `moving_closure_called_by_a_recursion_inside_an_ignored_closure`. Without the "code that Rust compiles" condition, the first and the third would become `L0509`, because each also takes an `FnOnce` closure.
- **Part 3:** no fixture has a tail self-call that passes another function value.
- **The explanations:** no example of `L0501`, `L0506` or `L0509` changes.

The heavy fixture tests did not run.

### What still fails, and with which error

- **A pass whose result outlives the lend stays `L0501`.** `(let (g (later f)) (f 1) g)` returns a closure over `f` and also calls `f`. The user wrote no borrow, so the compiler must not report `L0510`, `L0518` or `L0519` for a lend that it added. The prototype did, and those errors were worse.
- **Two passes in one call stay `L0501`.** Rust cannot lend `f` twice in `(use-both f f)`.
- **A closure that moves a capture is `L0509`** at a parameter that is now lent. `L0501` in the callee reported the same program before.
- **A recursion that keeps the function is `L0473`.** `(defn build (f n) (if (= n 0) f (build (fn (x) (f (+ x 1))) (- n 1))))` returns `f`, so `f` cannot be a borrow, and each round needs a larger type. The language cannot box it without an allocation that the source does not write. `L0473` already reports a type that grows without end. Today this program reaches rustc.
- **A trait method that passes a new closure to itself is `L0473`.** The trait's written signature gives the parameter's type to every `impl`. Today this program reaches rustc too.

### Costs

- **Dynamic dispatch.** Each call through a trait object parameter is an indirect call. A program pays it only where `knave check` or rustc refuses the program today, or in a function that nothing calls.
- **Stack depth.** A tail self-call that passes a new closure uses one frame per round. The closures already nest once per round, so no emission without allocation avoids this. In an optimized build, 20,000 rounds ran and 1,000,000 overflowed the stack. A tail self-call that swaps two function parameters or passes a named function also becomes a call. These fail in rustc today.

## What the builds do

### Build 1: lend a function parameter when the call's result cannot hold a closure

`docs/language/loans.md` already defines which results can hold a closure. This build needs no change to the loan check.

1. `each-year` with a `loop`, `walk` and the `for-each` form emit the Rust above, each shown by an emit fixture and a run fixture whose argument is an `FnMut` closure.
2. Run fixtures cover two passes in a row, a pass then a call, a pass in one branch, an alias, a local closure called twice that passes the parameter, and `(use-it f (f 1))`.
3. A parameter that a trait method needs as `Fn` is lent as `&f`, shown by an emit fixture.
4. The last use still moves, and a parameter that is passed on once keeps its kind and its Rust, shown by an unchanged snapshot of `function_parameter_mutual_recursion`.
5. A written `fn-once` parameter passed on twice, and `(use-both f f)`, stay `L0501`, shown by check fixtures.
6. A lend that comes back through recursion stays `L0501` until build 2 lands.
7. `closure_moves_called_capture` moves to `tests/fixtures/run/`, and `helpers_of_a_returned_closure_that_stay` loses its `L0501` on `size`.
8. `docs/language/closure-kinds.md` states part 1. It replaces "A pass moves the parameter, so it must be the last use."

### Build 2: trait objects and calls for recursive passes

It comes after build 1.

1. The mutual recursion, new-closure, tail self-call and `tree` shapes emit the Rust above, each shown by an emit fixture and a run fixture.
2. Run fixtures cover a recursive walk inside a `for-each` lambda, `sum-to`, a closure bound by a local, a call that returns a closure, an `Fn` parameter as `&dyn Fn`, and a lend of a trait object parameter to an `impl` parameter as `&mut *f`.
3. A tail self-call or a `recur` to a `defn` that passes a new closure, a named function or another function parameter compiles and runs, shown by a run fixture for each.
4. The three fixtures of dead recursions keep their snapshots.
5. A function with a trait object parameter still works as a value: `(run-it walk)` emits a closure that borrows its argument, shown by a run fixture.
6. An `FnOnce` closure passed to a trait object parameter is `L0509`, shown by a check fixture.
7. `docs/language/closure-parameters.md` states part 2, and `docs/language/functions.md` states part 3 beside "A function that calls itself in tail position compiles to a Rust loop."

### Build 3: report a recursion that keeps a growing function

It comes after build 2.

1. `build` above is `L0473` at the recursive call, in tail position and out of it, shown by check fixtures.
2. A trait method that passes a new closure to itself is `L0473`, shown by a check fixture.
3. The help names a fix that compiles, and the explanation of `L0473` has a closure example.
4. `docs/language/growing-types.md` states the case.

### Build 4: lend when the call's result can hold a closure

It comes after build 1. It accepts `(sum (map (iter xs) f))` twice in one function, which emits `xs.iter().map(&mut f)` and then `xs.iter().map(f)`.

1. The loan check counts a call of an `FnMut` parameter as a change of it. Without this, `(let (g (later f)) (f 1) (g 2))` passes the check and is rustc's `E0499`, as the prototype showed.
2. The two `map` passes compile and run, shown by a run fixture.
3. `(let (g (later f)) (g 1))` and then `(f 2)` compiles and runs, shown by a run fixture.
4. `(let (g (later f)) (f 1) (g 2))`, `(let (g (later f)) (f 1) g)` and `(vec f f)` report one `L0501` each and no `L0510`, `L0518` or `L0519`, shown by check fixtures.

### Effect on another item

Item rm-eedd rewrites the helps of `L0501` and `L0509` for a function parameter. Its criteria use a pass inside a `loop` and `closure_moves_called_capture`, and build 1 accepts both. If build 1 lands first, rm-eedd needs the programs that still fail, such as `(use-both f f)`.

## What stays out

- **A closure bound by a local.** `(local g (fn (n) (push! total n)))` passed on twice is also `L0501`. The same lend fixes it. Decision rm-c556 covers parameters only. With locals included, seven more `check` fixtures lend at least one pass.
- **A returned closure.** `(fn (n) (apply-once f n))` as a result still moves `f` and is `FnOnce`, because a closure's own body decides its kind.
- **A function given to a `loop` name.** `(loop (g f n 3) ...)` emits `g` as a `fn` pointer, and rustc reports `E0308` for a capturing `f`. This fails without any repeated pass.

## Decision

Waiting for the project owner. The question is: does Knave adopt option A? It differs from the text of decision rm-c556 in one point: the last pass moves the parameter instead of lending it. It also adds two points that the decision does not settle: a tail self-call that passes another function value becomes a call, and a recursion that returns or stores the growing function is `L0473`.

## Rejected options and why

- **Lend every pass, the last one included:** a function could no longer return or store its parameter after an earlier use.
- **Take `&mut impl FnMut` in a recursive function:** a new closure still makes a new type each round.
- **Make every parameter on a cycle a trait object:** it adds dynamic dispatch to programs that compile without it.

## Rule

[docs/language/closure-kinds.md: A closure's kind](../docs/language/closure-kinds.md#a-closures-kind)
