# RFC 0098: Name the type of a function parameter that `use<...>` must list

**Status:** Proposed
**Date:** 2026-12-22

Every "today" output below comes from a `knave` built from `main` at `6cf27a830`. Every "proposed" output comes from a prototype on that commit. rustc is 1.95.0 with edition 2024.

## Problem

This function changes `count`, takes a function and returns a closure:

```lisp
(defn adder! (count announce)
  (set! count (+ count 1))
  (announce)
  (local step 1)
  (fn (value) (+ value step)))
```

The closure keeps no borrow of `count`, so the emitted result must leave that borrow out with `+ use<...>`. Rust requires `use<...>` to list every type parameter of the function. An `impl Trait` parameter is a type parameter with no name, so no list is valid:

```text
error: `impl Trait` must mention all type parameters in scope in `use<...>`
```

`knave check` accepts the function, and `knave emit` reports `L0606`. Its help tells the user to copy the value:

```text
help: to change only this function's copy, wrap the body in `(let (count count) ...)`
```

The help changes what the program does, because the caller no longer sees the new `count`. `AGENTS.md` forbids making the user restructure code for a lifetime that the compiler could have decided.

**The same limit causes three more failures.** In each one, a function takes a function or an iterator, and its closure result keeps no borrow of another parameter. The examples use this function:

```lisp
(defn counter (items f)
  (let (count (len items))
    (fn () (f count))))
```

| The program | Today |
| --- | --- |
| calls `(counter xs f)`, then `(push! xs 4)`, then the result | `L0518`: `xs` changes while the result still borrows it |
| passes a temporary, as `(counter (vec 1 2 3) f)` | rustc's `E0716` |
| returns `(counter xs f)` from a function that borrows `xs` | rustc's `E0700` |

All three compile when `counter` takes no function, because the compiler then writes `+ use<>`.

## Options

### A. Name the parameter wherever the result leaves a borrow out (recommended)

**When a closure or iterator result leaves out a parameter, the compiler declares a named type parameter for each `impl Trait` parameter, and lists that name in `use<...>`.** Otherwise the parameter stays `impl Trait`.

```rust
fn adder<F: FnOnce()>(count: &mut i64, announce: F) -> impl Fn(i64) -> i64 + use<F> {
    *count += 1;
    announce();
    let step: i64 = 1;
    move |value: i64| value + step
}
```

A type that is not Copy follows the same rule. `(defn wrap! (s g) (set! s (str "a")) (fn (y) (g y)))` emits:

```rust
fn wrap<F: FnOnce(i64) -> i64>(s: &mut String, g: F) -> impl FnOnce(i64) -> i64 + use<F> {
    *s = "a".to_string();
    move |y: i64| g(y)
}
```

An iterator parameter takes a name too. A function `scaled!` that changes `factor` and returns `(map xs (fn (x) (* x by)))` for a local `by` emits:

```rust
fn scaled<I: Iterator<Item = i64>>(factor: &mut i64, xs: I) -> impl Iterator<Item = i64> + use<I>
```

A borrow that the result keeps stays in the list, beside the names. Here the result keeps `m` and `z`, and leaves out `calls`:

```rust
fn pick<'a, F: FnOnce(i64) -> i64>(
    calls: &mut i64,
    m: &'a [i64],
    z: &'a [i64],
    f: F,
) -> impl FnOnce() -> i64 + use<'a, F>
```

`counter` needs the rule although it changes nothing:

```rust
fn counter<F: FnOnce(i64) -> i64>(items: &[i64], f: F) -> impl FnOnce() -> i64 + use<F>
```

**The names.** A function parameter takes `F` and an iterator parameter takes `I`. If that letter is taken, the parameter takes the next free letter. These names are taken:

- the function's other type parameters
- every item that the function's module emits

The second rule is necessary. With `(struct f (n int))` in the program, a type parameter named `F` hides the struct, and rustc reports `E0574` at `F { n: 3 }`. With the rule, the parameter is `G`. The declarations follow the function's own type parameters, as `fn wrap<F, G: FnOnce(F) -> i64>(calls: &mut i64, x: F, g: G) -> impl Fn() -> i64 + use<F, G>`.

**The loan check must change with the signature.** `ResultTies::opaque_result_captures` in `src/ownership/result_ties.rs` ties the result to every borrow when the function has an `impl Trait` parameter. If only the emitter changed, `adder!` would compile, and a caller that reads `total` while the closure lives would still get a false `L0518`. The check must skip each parameter that the result leaves out.

### B. Name the parameter only where `L0606` is reported today

This option removes `L0606` and changes no program that compiles today. It leaves the three failures of the table. The emitted signature would also depend on whether the function changes a parameter, which is a special case that the user must learn.

### C. Name every `impl Trait` parameter

Every function that takes a function would emit `<F: Fn(i64) -> i64>`. The rule needs no condition, but most functions return no closure and read better with `impl Fn(i64) -> i64`. It changes the output of most programs that pass a function.

### D. Return a boxed closure

`Box<dyn Fn(i64) -> i64>` needs no `use<...>`. It allocates where the source writes no allocation, which `AGENTS.md` forbids. The box also needs a lifetime bound for whatever `announce` borrows.

### E. Keep `L0606` with another help

No help can keep the change to the caller's value and keep the function whole. The first fix that `knave doc L0606` shows splits the work between the function and its caller.

## Recommendation

Option A. It accepts the `L0606` programs and the programs of the table with one rule, and it changes few emitted signatures.

### Evidence

The prototype changed `src/emit/items.rs`, `src/emit/result_capture.rs` and `src/ownership/result_ties.rs`.

- **The two `L0606` fixtures.** Both compile and run. `uncapturable_changed_copy` prints `ready`, `11` and `2`. `uncapturable_changed_owned_parameter` prints `8` and `a`. In both, the caller reads the changed value.
- **The failures of the table.** All three programs compile and run.
- **Other shapes.** These compile and run too: two function parameters, an iterator parameter of owned and of borrowed items, a written type variable, a written `(mut int)`, a call of one such function from another, a result that keeps one borrow, and one that keeps two.
- **Emitted Rust.** Of all the top-level fixtures of `run`, `emit` and `corpus`, four print different text: the two `L0606` fixtures, `changed_parameter_copied_by_help` and `returned_closure_beside_a_function_parameter`. The last two gain the named parameter in three signatures, and print the same output when run.
- **Diagnostics.** Of all the top-level fixtures of `check`, `loans`, `text`, `lint` and `agree`, two differ: `closure_result_borrows_a_borrowed_argument_beside_a_closure` and `closure_result_borrows_a_borrowed_argument_beside_an_iterator`. Each loses an `L0518`. Both programs now compile and run, so each `L0518` reported only the limit that this RFC removes.
- **Tests.** The unit tests under `ownership::` and `emit::` pass, and `cargo xtask agree` exits 0. The heavy fixture tests did not run.
- **Cost.** By callgrind in a debug build, `knave emit` ran 0.0002% more instructions on `generic_types` and 0.004% more on `call_chain`.

## What the build does

1. Make `ResultCapture::plan` choose `Precise` whenever the result leaves a parameter out. Remove `CapturePlan::Uncapturable`.
2. Add one object that names the opaque parameters of a function. It gives each name, its bound and the parameter's type. Make `RustTypes` write the bound without `impl`. The prototype edits the emitted text instead, which the build must not do.
3. Make `opaque_result_captures` skip the parameters that the result leaves out.
4. Move both `L0606` fixtures to `tests/fixtures/run/`. Move both `check` fixtures that lose their `L0518` there too.
5. Add a run fixture for each row of the table, for the iterator parameter, for two function parameters, for a result that keeps two borrows and for a struct named `f`.
6. Add a loans fixture for a closure argument whose captured value changes while the result lives, which stays `L0518`.

### What the build removes

**The build removes `L0606` and its help.** The help is: "to change only this function's copy, wrap the body in `(let (count count) ...)`", or `(let (s (clone s)) ...)` for a type that is not Copy. It is written in `EmitProblems::uncapturable_changed_parameter`. These go with it:

- the code `UNCAPTURABLE_CHANGED_COPY` and its explanation, `expand/src/diagnostic/explanations/L0606.md`
- `uncapturable`, `uncapturable_problem` and the methods that only they call in `src/emit/unlent_parameters.rs`

`ParameterCopy` stays, because the help of `L0517` uses it. No later diagnostic takes the number `L0606`.

### What the build changes in `docs/language.md`

Both sentences are in Ownership, "Modes":

- The sentence that starts "Rust cannot name an `impl Trait` parameter in `use<...>`" becomes the rule of option A, with the emitted `adder` as its example.
- The sentence "A written `mut` parameter keeps the borrow its signature names, so it is no `L0606`, and the result keeps every borrow" goes away. A function without a function parameter already leaves a written `(mut int)` out of its closure result. With the rule, a function with one does the same.

## What stays out

- **A borrow inside the function argument.** Rust requires `use<...>` to list `F`, so the result keeps whatever the argument captured, even when the closure never uses it. A caller that passes `(fn () (println (len names)))` to `adder!` cannot change `names` while the result lives. That stays `L0518`.
- **A trait method.** The compiler writes no `use<...>` on a trait method's result, with or without a function parameter, so its result keeps every borrow. It never reports `L0606`.
- **A closure that holds a local built by such a call.** `(local g (counter xs f))` followed by `(fn () (g))` still ties the result to `xs`, and a caller that changes `xs` gets rustc's `E0502`. It fails the same way when `counter` takes no function.
- **A function argument that returns a borrow.** `(defn namer (make) (fn () (make)))` called with `(fn () (as-str name))` is rustc's `E0106`, today and with this RFC. It needs a named lifetime in the result and not a named type.
- **RFC 0096.** It decides which kept borrows share a lifetime. This RFC decides how a function parameter appears beside them. Neither needs the other.

## Decision

Waiting for the project owner. The question is: does the compiler name the parameter wherever the result leaves a borrow out (option A), or only where `L0606` is reported today (option B)?

## Rejected options and why

- **Name it only where `L0606` is reported today:** it keeps a false `L0518` and two rustc errors that have the same cause.
- **Name every `impl Trait` parameter:** it makes most signatures harder to read for no gain.
- **Return a boxed closure:** it allocates where the source does not.
- **Keep `L0606` with another help:** the user would still restructure code that the compiler can accept.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership)
