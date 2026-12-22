# RFC 0100: A returned closure copies a Copy parameter that the function changes

**Status:** Proposed
**Date:** 2026-12-22

Every "today" output below comes from a `knave` built from `main` at `6cf27a830`. Every "proposed" output comes from a prototype on that commit, unless the text says otherwise. rustc is 1.95.0 with edition 2024.

## Problem

This function changes the caller's number, then returns a closure that reads it:

```lisp
(defn adder! (x)
  (set! x (+ x 1))
  (fn (y) (+ x y)))
```

`x` is a `&mut i64`, and a closure that kept that borrow would lock the caller's value. `knave check` reports `L0517`, with this help:

```text
help: copy it first with `(let (value x) ...)` and use `value` in the closure
```

An `int` is Copy, so the compiler can take the copy itself. `AGENTS.md` forbids making the user restructure code for a lifetime that the compiler could have decided. The same function without the `set!` compiles today, and its closure already holds a copy of `x`.

## Options

### A. Copy the parameter where the closure is made, if nothing changes it later (recommended)

**A returned closure takes its own copy of a changed parameter when all three conditions hold:**

1. The parameter's type is Copy. For a written `(mut int)`, that is the type behind the `mut`.
2. The closure only reads the parameter.
3. The function does not change the parameter while the closure can still be used.

Otherwise the program stays `L0517`. "Returned" keeps the meaning it has for `L0517` today: the closure is the tail, a returned local, a part of the result, inside a returned iterator, or called by a returned closure.

The compiler writes the `let` that the help asks for today:

```rust
fn adder(x: &mut i64) -> impl Fn(i64) -> i64 + use<> {
    *x += 1;
    let x_2: i64 = *x;
    move |y: i64| x_2 + y
}
```

`+ use<>` leaves the borrow of `x` out of the result, so the caller can read and change its variable while the closure lives. With `base` at 1, `(let (add (adder! base)) ...)` prints 12 for `(add 10)`, before and after `(set! base 50)`.

**The name.** `x_2` is what `(let (x x) ...)` emits today. The emitter gives a second binding of a name a number, and this design adds no other rule.

**A closure that is not the tail** gets a block, so the copy is visible only to it. `(local f (fn (y) (+ y x)))`, followed by a use of `f` and `x`, emits:

```rust
let f = {
    let x_2: i64 = *x;
    move |y: i64| y + x_2
};
println!("{}{}", f(1), x);
f
```

A closure inside a returned iterator gets the same block:

```rust
fn shifted<'a>(x: &mut i64, xs: &'a [i64]) -> impl Iterator<Item = i64> + use<'a> {
    *x += 1;
    xs.iter().map({
        let x_2: i64 = *x;
        move |i: &i64| *i + x_2
    })
}
```

**Other shapes:**

| The parameter | The emitted copy |
| --- | --- |
| a written `(mut int)`, read as `(deref t)` | `let t_2: i64 = *t;` and `move \|\| t_2` |
| passed to a `(ref int)` parameter, as `(show x)` | `let x_2: i64 = *x;` and `move \|\| show(&x_2)` |
| a written `(mut a)` where `a` is `copy` | `let x_2 = *x;`, in a function with `<A: Copy>` and `+ use<A>` |
| a Copy type above 16 bytes, such as `(pair i128 int)` | `let p_2: (i128, i64) = *p;` |
| two changed parameters | one `let` for each |

The size of the type does not matter. The user's `let` copies a large value today, and so does a returned closure over a local. Rust copies a Copy value without a clone or an allocation, so the rule adds neither.

#### What stays `L0517`

**A type that is not Copy.** The compiler never writes a clone that the source does not. The help stays as it is:

```text
help: copy it first with `(let (value (clone name)) ...)` and use `value` in the closure
```

A struct that the program changes is not Copy, by the Struct traits rule, so it takes this help too.

**A closure that changes the parameter.**

```lisp
(defn counter! (start)
  (fn () (set! start (+ start 1)) start))
```

`set!` on a parameter changes the caller's variable ([RFC 0060](0060-set-infers-mut.md)). On a hidden copy, the change would never reach the caller, and nothing would say so. Only the user can say that a private count is what they want, and the help's `let` says it.

**A parameter that changes while the closure lives.**

```lisp
(defn snap! (x)
  (set! x (+ x 1))
  (local g (fn () x))
  (set! x (+ x 10))
  g)
```

In a language with a garbage collector, `g` returns the last value of `x`. A copy made with `g` holds the value before the last change. The compiler must not choose between them without a word.

Condition 3 is about the order in which the program runs, not the order of the text:

- `(if up (fn () x) (do (set! x (+ x 1)) (fn () 0)))` is accepted. The change is on the other branch.
- A closure made in a loop and passed to `recur` stays `L0517` if the next turn changes `x`.

The loan check already answers this question. A closure that read `x` through a borrow would hold a loan of `x`, and `L0518` reports a change of a place while a loan of it lives.

#### The messages that stay

A user will now see `adder!` accepted and `snap!` rejected, so the report must say why. The title, the note and the help stay. The build changes the labels, as this text shows. The prototype does not implement them:

```text
error[L0517]: a returned closure cannot use `x`, which `snap!` changes
  |
3 |   (local g (fn () x))
  |                   ^ the closure uses `x` here
4 |   (set! x (+ x 10))
  |         - `x` changes here, while the closure can still be used
```

When the closure itself changes the parameter, the label is on that change and reads "the closure changes `start` here".

### B. Copy the parameter in every returned closure

This option drops conditions 2 and 3, so no Copy parameter is ever `L0517`. `counter!` would count without changing the caller's variable, although its `set!` and its `!` both say that it does. `snap!` would return an old value. Both programs would compile and print something other than what they say.

### C. Keep the borrow, and tie the result to it

The closure keeps the `&mut`, and the signature says so with `+ use<'_>`. Nothing is copied. The caller then cannot read its variable until the closure is dropped, so `adder!` would trade an error in the function for an error at each caller. The next section compares this option with rm-e9c0.

### D. Keep `L0517`

The user writes a `let` that has one possible form and that the compiler already spells out.

## How this relates to rm-e9c0

**rm-e9c0 has no answer yet.** That research asks whether the regions of [RFC 0065](0065-no-failure-reaches-rustc.md) let Knave accept a closure that `L0517` rejects. It waits on rm-a4ac, which is open. This design therefore holds for either answer.

**The two cover different programs.** A region lets the compiler prove that a borrow is safe. This design has no borrow to prove: the closure owns its copy.

| The closure | This RFC | What rm-e9c0 can still change |
| --- | --- | --- |
| reads a Copy parameter that does not change later | accepted, by value | nothing |
| changes the parameter | `L0517` | could keep the `mut` borrow |
| reads a type that is not Copy, as its `greeter!` does | `L0517`, with the `clone` help | could keep the borrow |
| reads a Copy parameter that changes later | `L0517` | nothing: Rust also rejects the change while the borrow lives |

**For the first row, a copy stays better than a borrow, even with regions.** This Rust is what option C would emit for `counter!`:

```rust
fn counter(start: &mut i64) -> impl FnMut() -> i64 + use<'_> {
    move || {
        *start += 1;
        *start
    }
}
```

rustc accepts the function. It rejects a caller that reads its variable after the last call of the closure in the same block (`E0502`), because a value of an `impl` type can have a destructor that runs at the end of the block. The caller compiles when an inner block holds the closure. A by-value copy has no such limit.

If rm-e9c0 accepts more closures, it replaces `L0517` on the rows that stay. The rule of option A does not change.

## Recommendation

Option A. It removes an error where the program has one meaning, and it keeps the error where the program could have two.

### Evidence

The prototype replaced the parameter in the typed program after the mode rewrite, with a `let` around the closure.

- **Probe programs.** These shapes compile and run with the right output: a tail closure, a returned local, `map`, `filter`, a closure called by a returned closure, a closure in an `option`, a written `(mut int)`, a `(ref int)` argument, a generic parameter, a 32-byte pair and two parameters.
- **Same Rust as the help.** `adder!` emits the same text as the same function written with `(let (x x) ...)` on `main`.
- **Fixtures.** `knave emit` prints the same text for every top-level fixture of `run`, `emit` and `corpus`. `knave check` prints the same text for every top-level fixture of `check`, `loans`, `text`, `lint`, `agree` and `run`, except the four `check` fixtures below. Each of them only loses `L0517` reports.
- **Tests.** The 326 unit tests under `ownership::` pass, and `cargo xtask agree` exits 0. The heavy fixture tests did not run.
- **Cost.** By callgrind in a debug build, `knave emit` ran 0.02% more instructions on `call_chain` and 0.01% more on `generic_types`.

**What the prototype gets wrong.** The build must not copy these parts:

- It compares positions in the text for condition 3, so it rejects the `if` above, and it accepts a loop that changes `x` on its next turn.
- It runs after the match binders have their modes, so `(match o ((some n) n) (none 0))` in the closure emits `*n` for an `i64`. The help's `let` emits `n` today. The copy must exist before the mode rewrite.
- It writes the copy twice for a closure that the function returns from two branches.

### Programs that then fail in rustc

`L0517` hides other errors today. These programs pass `check` under option A and fail in rustc. Each one fails in rustc today too, once the user follows the help:

| The program | rustc | Today, with the help's `let` |
| --- | --- | --- |
| two different closures in the branches of an `if` | `E0308` | the same, and also with a parameter that never changes |
| a closure that returns a closure, or a closure in a `loop` binder | `E0308` | the same |
| a closure in a `pair` that the caller binds with `let` | `E0308` | the same |
| the caller reads its variable while a `vec` of the closures lives | `E0502` | the same |
| the caller reads its variable while the result of a trait method lives | `E0502` | the same |

The first three rows are about closure types and not about this rule. The last two have one cause: the emitted signature has no `+ use<...>` there, so the result keeps the borrow of `x`, and the loan check does not know it. The build must teach the loan check that fact, so that the caller gets `L0518`.

## What the build does

1. Add one object that decides the three conditions for each returned closure and each changed parameter. It takes condition 3 from the liveness of the loan check.
2. Insert the copy as a `let` binding before the mode rewrite, once for each closure, in parameter order.
3. Report `L0517` only for the closures that the object refuses, with the labels above.
4. Make the loan check tie the result to a changed parameter in the last two rows of the table, and add a `loans` fixture for each.
5. Split the four `check` fixtures. The accepted functions move to `run` fixtures, and the rest stay:

| Fixture | Accepted | Still `L0517` |
| --- | --- | --- |
| `returned_closure_reads_changed_parameter` | `called-adder!`, `looped-adder!`, `seeded-adder!` | `snap!`, `shown-adder!`, `walk!`, `branch-adder!`, `bumped-adder!` |
| `returned_closure_reads_through_ref_parameter` | `reader!` | |
| `returned_closure_uses_written_mut_parameter` | `bump-ref!` | `counter!`, a `vec` |
| `returned_value_reads_changed_parameter` | `scaled!`, `shifted!` | `recorder!`, for `log` only |

`seeded-adder!` passes `check`, but it is a closure in a `loop` binder, so it cannot run until that gap closes.

6. Add `run` fixtures for each shape in this RFC, and `check` fixtures for the `if` and the loop of condition 3.

**Build this after [RFC 0098], if the owner accepts it.** `scaled!` takes a function, so its signature needs `use<...>` beside an `impl Fn` parameter. Without RFC 0098 it goes from `L0517` in `check` to `L0606` in `emit`. RFC 0098 is on the branch `design-rm-d69d`.

### What the build removes

The help `(let (value x) ...)`, and `(let (value (deref t)) ...)` for a written `(mut int)`, no longer appear for a closure that only reads a Copy parameter that does not change later. Both stay for the other two Copy cases. `(let (value (clone name)) ...)` stays for every type that is not Copy.

### What the build changes in the docs

- **`docs/language.md`, Ownership, "Modes".** The sentence that says such a closure "cannot use the parameter, even to read it" becomes the rule of option A. The sentence that follows says that the rule covers a parameter of any type. It must name the cases that stay.
- **`expand/src/diagnostic/explanations/L0517.md`.** Its erroneous example is `adder!`, which compiles under option A. `counter!` replaces it. The text "even only to read it" goes away.
- **`prelude/place.knv`.** The doc of `set!` says that a function cannot return a closure that uses a parameter it also changes. It must state the narrower rule.

## What stays out

- **A Copy field of a value that is not Copy.** `(fn (k) (+ k (:x p)))` needs only `p.x`, but the help clones all of `p`. The compiler could copy the field alone. That is a separate rule, because a parameter that does not change also lends the whole value today.
- **A local that changes after a returned closure copies it.** With `(local x y)`, `(local g (fn () x))` and `(set! x (+ x 10))`, the program compiles today and `g` returns the old value. rm-081d described the same loss for a closure that changes the local. Condition 3 keeps parameters free of it.

## Decision

Waiting for the project owner. The question is: does the compiler copy a changed Copy parameter only when the closure reads it and nothing changes it later (option A), or in every returned closure (option B)?

## Rejected options and why

- **Copy in every returned closure:** a `set!` would silently stop reaching the caller, and a closure could silently return an old value.
- **Keep the borrow and tie the result to it:** it locks the caller's variable where a copy leaves it free.
- **Keep `L0517`:** the user would write the one `let` that the compiler can write.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership)

[RFC 0098]: https://github.com/knave-lang/knave/blob/design-rm-d69d/rfcs/0098-name-function-parameters-in-use.md
