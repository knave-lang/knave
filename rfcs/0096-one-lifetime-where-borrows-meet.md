# RFC 0096: One lifetime where borrows meet

**Status:** Proposed
**Date:** 2026-12-22

Every "today" output below comes from `knave emit` or `knave run` built from `main` at `00ce04a42`. Every "proposed" output comes from a prototype on that commit.

## Problem

A local can end up holding a borrow of either of two parameters:

```lisp
(defn walk (items other)
  (let (it (iter other))
    (set! it (iter items))
    it))
```

Rust gives the local one type with one lifetime, so both parameters need that lifetime when the local reaches the result. Rust requires this even though the `set!` replaces the first borrow: rustc 1.95 rejects a `walk` that names only `items`.

The roadmap item quotes a sentence of `docs/language.md` (Ownership, "Modes"): the local "needs one lifetime shared by both, which the compiler does not write yet, so rustc rejects the function". Commit `e727967bf` already removed that sentence and fixed the case where the function returns a closure:

```rust
fn walker<'a>(items: &'a [i64], other: &'a [i64]) -> impl FnOnce() -> i64 {
    let mut it = other.iter();
    it = items.iter();
    move || crate::rt::count(it)
}
```

**The same local still fails in rustc when the function returns anything else.** `knave check` accepts each of these programs:

| The function returns | Today | rustc |
| --- | --- | --- |
| the local, an iterator of borrows | `fn walk<'a>(items: &[i64], other: &'a [i64]) -> impl Iterator<Item = &'a i64>` | `E0621` |
| the local, an `option` or a struct that holds a borrow | `fn pick<'a>(items: &[i64], other: &'a [i64]) -> Option<&'a i64>` | `E0621` |
| an iterator built from the local, whose items hold no borrow, as `(map it (fn (x) (* x 2)))` | `fn walk(items: &[i64], other: &[i64]) -> impl Iterator<Item = i64>` | `E0700` |
| nothing, after it pushes the local onto a third parameter | `fn add<'a>(cars: &mut Vec<Option<&i64>>, left: &[i64], right: &'a [i64])` | `E0621` |

The first two rows also fail when the second borrow arrives through a `recur`, a `push!`, a `match` binder or the closure of a `for-each`. The third row fails without any local, as in `(map (if flag (iter items) (iter other)) f)`.

There are two causes:

- `BodyFlows` in `src/ownership/regions/body_flows.rs` decides which parameters reach a result with a visible borrow. It records what a local's `let` holds and ignores every later write. It also skips a `let` whose body returns `unit`.
- `ResultHeldParameters` follows later writes, but only for a result that is a closure.

Decision rm-d936 says that rustc rejecting the emitted Rust is always a bug.

## Options

### A. Share a lifetime where borrows meet (recommended)

**Two borrows meet when one value can hold either of them.** The compiler gives one lifetime to all the parameters whose borrows meet, when the result or a stored value can hold that value.

Step 1 finds the sources of each local. The sources are the parameters whose borrow the local can hold. They come from every value the local is given:

- the value of its `let` or its `loop` binding
- the value of each `set!`, of the local or of one of its fields
- each `recur` argument for a `loop` binder
- each argument that a call stores in the local, by the rule under "Stored borrows"
- for a `match` binder, the matched value
- for a parameter of a closure that a call takes, the call's other arguments

A value that names another local adds that local's sources. The compiler repeats the step until no set grows. The order of the writes does not matter, because rustc ignores it too.

Step 2 finds where borrows meet:

- a local, across the values it is given
- the branches of an `if` and the arms of a `match`
- the arguments of a call whose parameters share a type variable, when the call's result can hold a borrow. A function-typed parameter does not count, because its captures are not values of that type variable
- the arguments of a call for parameters that the called function itself gives one lifetime

Step 3 writes the lifetime:

- **A result whose type shows the borrow.** Every source of the result takes the shared lifetime `'a`, as "Borrowed results" says today. Only the set of sources changes.
- **A closure or an iterator.** Among the parameters that the result keeps, those whose borrows meet take one lifetime. That lifetime is the function's `'a` when it has one. Every other kept parameter stays elided, or takes a lifetime of its own beside `+ use<...>`, as today.
- **A stored value.** Every source of the stored value takes the shared lifetime with the target, as "Stored borrows" says today.

The local from the roadmap item, returned:

```rust
fn walk<'a>(items: &'a [i64], other: &'a [i64]) -> impl Iterator<Item = &'a i64> {
    let mut it = other.iter();
    it = items.iter();
    it
}
```

The same local under `(map it (fn (x) (* x 2)))`:

```rust
fn walk<'a>(items: &'a [i64], other: &'a [i64]) -> impl Iterator<Item = i64> {
    let mut it = other.iter();
    it = items.iter();
    it.map(move |x: &i64| *x * 2)
}
```

The same local, pushed onto a third parameter:

```lisp
(defn add! (cars left right)
  (let (chosen (first left))
    (set! chosen (first right))
    (push! cars chosen)))
```

```rust
fn add<'a>(cars: &mut Vec<Option<&'a i64>>, left: &'a [i64], right: &'a [i64]) {
    let mut chosen = left.first();
    chosen = right.first();
    cars.push(chosen)
}
```

A trait method follows the same rule, in the trait and in each impl. A method `pick` whose local takes a borrow of `other` and then one of a field of `self` emits `fn pick<'a>(&'a self, other: &'a [i64]) -> Option<&'a i64>`.

A parameter that the local never holds stays elided. So does a parameter held only by a local that the result cannot reach.

**The loan check needs no change.** It reads the same regions. With `(local r (pick a b))`, a `(push! a 4)` before a use of `r` becomes `L0518`, where today rustc reports `E0621` inside `pick`.

**One closure signature gets shorter.** A closure that keeps two borrows apart needs no shared lifetime, but the rule of `e727967bf` writes one. For `(fn () (+ (len items) (len other)))`:

```rust
// today
fn walk<'a>(items: &'a [i64], other: &'a [i64]) -> impl Fn() -> i64
// proposed
fn walk(items: &[i64], other: &[i64]) -> impl Fn() -> i64
```

### B. Share a lifetime among every parameter the result keeps

This option applies today's closure rule to iterators. It needs step 1 and not step 2. It makes a program that compiles today fail:

```lisp
(def drained (rust "{0}.drain(..)" (where (a) (fn ((mut (vec a))) (iterator a)))))
(defn walk! ((names (mut (vec (ref int)))) (other (ref (vec int))))
  (map (drained names) (fn (s) (+ (deref s) (len other)))))
```

```rust
// today, and under option A
fn walk(names: &mut Vec<&i64>, other: &[i64]) -> impl Iterator<Item = i64>
// under option B
fn walk<'a>(names: &'a mut Vec<&'a i64>, other: &'a [i64]) -> impl Iterator<Item = i64>
```

Under option B, a caller that passes `(mut a)` cannot use `a` again: a later `(push! a ...)` is rustc's `E0499`. The option also adds `'a` to every `map` whose closure captures a second parameter, which compiles without it.

### C. Report an error

`knave check` would reject a local that holds borrows of two parameters, with a help that restructures the code. `AGENTS.md` forbids making the user restructure code for a lifetime that the compiler could have decided.

## Recommendation

Option A. It is the only option that accepts every program in the table and keeps every program that compiles today. It also states one rule for closures, iterators, visible borrows and stored borrows.

### Evidence

The prototype changed nine files under `src/ownership/regions/`, `src/types/` and `src/emit/`.

- **Probes.** Of 48 small programs, 25 fail in rustc on `main`. With the prototype, 23 of those compile and run. One reports `L0518`, which is correct. One still fails in rustc, as "What stays out" says. The other 23 still compile and print the same output.
- **Fixtures.** `knave emit` printed the same text for all 1491 top-level fixtures of `run`, `emit` and `corpus`. `knave check` printed the same text for all 1661 fixtures of `check`, `loans`, `text`, `lint` and `agree`.
- **Tests.** The 326 unit tests under `ownership::` pass, and `cargo xtask agree` exits 0 on seeds 0 to 19. The heavy fixture tests did not run.
- **Cost.** `knave emit` in a debug build ran 0.23% more instructions on `generic_types`, 0.53% more on `literal_inference` and 0.92% more on `call_chain`, by callgrind. The build must measure this again in a release build.

### What the build does

1. Add one object that lists every value each local of a function is given. Make `BodyFlows` and `ResultHeldParameters` both read it, so that step 1 is stated once. The prototype states it twice.
2. Skip the repeat of step 1 when no local has a second value, to keep the cost down.
3. Add a parameter role for the parameters whose borrows meet, beside `HeldByResult`. `ResultCapture` reads that role to choose which parameters share a lifetime.
4. Follow stores through a local that borrows a parameter as `mut`, as in `(let (into (mut cars)) (push! into x))`. A store into any other local is a value given to that local, not a store into a parameter.
5. Add run fixtures for each row of the table, for each kind of write in step 1 and for the trait method. Add a run fixture for the `drained` program, which option B breaks. Add an emit fixture for the closure that keeps two borrows apart, and a loans fixture for the `L0518` above.

### What the build changes in `docs/language.md`

The quoted sentence is gone, so these sentences of Ownership change instead:

- **"Modes".** The build removes the sentence that starts "A closure result that keeps the elided borrows of two or more parameters gives them one named lifetime" and ends "in the body of `(let (it (iter other)) ...)`". The sentence after it, "When the function already has the shared lifetime `'a`, those parameters take it", moves with the rule.
- **"Borrowed results".** The build adds the rule of option A: the sources of a local, where borrows meet, and the example of the roadmap item.
- **"Stored borrows".** The build adds that a stored local lends each of its sources.

### What stays out

- **A local that also borrows a value of the function.** With `own` a local vector, `(set! found (first own))` before `found` is returned is rustc's `E0515` today and after this RFC. No lifetime makes that program safe, so it needs a diagnostic. Item rm-4fd9 covers a returned borrow of a temporary, not this case.
- **`set!` of a local whose own type is a reference.** `(let (longest left) (set! longest right) ...)` on two `str` parameters is `L0401` today, because `set!` expects a `mut` target. The rule covers such a local once the checker accepts the `set!`. A `loop` binder already works.
- **A result type that Rust cannot name.** `(some it)` for an iterator `it` emits `Option<_>`, which is rustc's `E0121`. It fails with one parameter too.
- **A lifetime the user writes.** A written lifetime stays exact.

## Decision

Waiting for the project owner. The questions are:

1. Does the compiler share a lifetime only where borrows meet (option A), or among every parameter the result keeps (option B)?
2. If option A, does the rule also replace today's closure rule, which drops `'a` from a closure that keeps two borrows apart? The recommendation is yes, so that closures and iterators follow one rule.

## Rejected options and why

- **Share a lifetime among every parameter the result keeps:** it rejects a caller that compiles today, and it adds a lifetime to signatures that need none.
- **Report an error:** it makes the user restructure code for a lifetime that the compiler can decide.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership)
