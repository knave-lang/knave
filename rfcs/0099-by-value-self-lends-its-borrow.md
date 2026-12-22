# RFC 0099: A by-value `self` can lend its borrow to a trait method's result

**Status:** Proposed
**Date:** 2026-12-22

Every "today" output below comes from a `knave` built from `main` at `1d39afb4a`. Every "proposed" output comes from a prototype on that commit, unless the text says that the Rust was written by hand. The Rust ran on rustc 1.95.

## Problem

`car` holds a borrow, and this impl returns it:

```lisp
(defstruct car :model str)

(trait garage
  (echo (fn (self (ref str)) (ref str))))

(impl garage car
  (echo (c name) (:model c)))
```

As a plain function, `(defn echo (c name) (:model c))` compiles. As a trait method it is `L0605`, with this help:

```text
= help: take this parameter as `(ref self)` in the trait's signature `(fn (self (ref str)) (ref str))`, so the result can borrow from it
```

The program is safe. Rust accepts it when the trait and the impl say `where Self: 'a`, which means that every borrow inside the implementor lives at least as long as the result. The compiler can write that bound. `AGENTS.md` says to never make the user restructure code for a lifetime that the compiler could have decided.

**The help can also break a caller.** With `(ref self)`, the result borrows from the car itself and not only from its text. A function that builds a car and returns the method's result then fails, because the car is a local. rustc reports `E0515` for the hand-written Rust.

`docs/language.md` gives the reason for the error today: every generic caller of the method would have to prove the bound. The sections below measure that cost.

## Options

### A. Write the bound when an implementor needs it (recommended)

**A trait method lends `self` when all of these hold:**

1. The trait writes a parameter as `self` by value.
2. The result holds a borrow outside `self`, such as `(ref str)`, `(option (ref str))` or `(pair self (ref str))`.
3. No parameter that takes the result's lifetime is a reference to `self`. Such a reference already implies the bound in Rust.
4. In the default body or in any impl, the borrow inside a by-value `self` can reach that borrow of the result.

Condition 4 follows a value through a call by the kind of the callee:

| The callee | The arguments that can reach the result |
| --- | --- |
| a function of the program | those its result borrows from |
| a `rust` template | those its type ties to the result |
| a trait method | those its trait's signature ties to the result, and `self` when the method lends `self` |
| a closure written where it is called | those its body returns |
| any other function value | all of them |

The last row can write a bound that no body needs. It never lets a program reach rustc and fail there.

**When a method lends `self`, the trait and every impl name the result's lifetime and carry the bound.** Rust requires the same bound in both: an impl alone cannot add it. The program above emits:

```rust
trait Garage {
    fn echo<'a>(self, _: &'a str) -> &'a str
    where
        Self: Sized + 'a;
}

impl<'a> Garage for Car<'a> {
    fn echo<'b>(self, name: &str) -> &'b str
    where
        Self: 'b,
    {
        self.model
    }
}

impl Garage for Van {
    fn echo<'a>(self, name: &'a str) -> &'a str
    where
        Self: 'a,
    {
        name
    }
}
```

**The same rule covers a method with no borrowed parameter.** `(model-of (fn (self) (ref str)))` gives its result `'static` today, so returning a field of `self` is `L0605`. When the method lends `self`, it emits:

```rust
fn model_of<'a>(self) -> &'a str
where
    Self: Sized + 'a;
```

A caller with a `van`, which holds no borrow, still gets a `'static` result from it.

**A generic function takes the bound only when it returns the lent borrow.** A type parameter `T` takes `T: 'a` when a value whose type names `T` lends its borrow, through a call of a method that lends `self`, to the function's result. A call of a function that has the bound counts too. The compiler repeats this over methods and functions until nothing changes. The bound names the result's own lifetime: the written one when the signature writes one, and the shared `'a` otherwise.

```lisp
(type relay (where ((a garage)) (fn (a (ref str)) (ref str))))
(defn relay (g label) (echo g label))
```

```rust
// today, with no implementor that lends
fn relay<A: Garage>(g: A, label: &str) -> &str
// proposed, with `car` above
fn relay<'a, A: Garage + 'a>(g: A, label: &'a str) -> &'a str
```

A trait where no body lends `self` emits the Rust it emits today.

#### What the bound costs generic callers

| The generic caller | What changes |
| --- | --- |
| uses the result inside its body, as `(len (echo g label))` | nothing: `fn shown<A: Garage>(g: A) -> i64` |
| calls the method and returns another parameter | nothing |
| returns the result, directly or in an `option`, a struct or a closure | the signature gains `'a` and `A: 'a`, which the compiler writes |
| returns the result of a function that has the bound | the same |

The user writes nothing for any row. The Knave signature stays `(where ((a garage)) (fn (a (ref str)) (ref str)))`.

**One kind of call becomes an error that is not one while no implementor lends.** The implementor's own borrow must live as long as the result, even for an implementor that never lends it:

```lisp
(defn keep (name)
  (let (m (str "Leaf"))
    (echo (->car (ref m)) name)))
```

When `car` returns `name`, this runs. When any implementor of `garage` lends `self`, it is an error, because one Rust signature serves every implementor. The caller of a type that holds no borrow, such as `van`, never sees this. A program with an implementor that lends `self` does not compile today, so this error reaches almost no program that compiles today. The exception comes from the last row of the table. An impl may pass `self` to a function value whose result borrows nothing from it. That method gains a bound that it does not need, and a caller such as `keep` stops compiling. The build should look for this shape in the fixtures, because the prototype did not implement that row.

### B. Write the bound on every method of this shape

The compiler would write the bound for conditions 1 to 3 without looking at the bodies. The signature would not depend on the impls. But `keep` above would stop compiling for traits where nothing lends, and traits that need no bound would gain two lines for each method. The shared lifetime of a trait method already depends on the bodies, so option A adds no new kind of rule.

### C. Give the trait a lifetime parameter

```rust
trait Garage<'s> {
    fn echo(self, _: &'s str) -> &'s str where Self: Sized;
}
impl<'b> Garage<'b> for Car<'b> { /* ... */ }
```

Generic callers then need no `T: 'a`, but every bound on the trait names a lifetime. A caller that passes a borrow of its own local must write `T: for<'x> Garage<'x>`, and rustc rejects `Car` there: "implementation of `Garage` is not general enough". That caller works under option A.

### D. Keep the error and record an exception in `AGENTS.md`

The user keeps rewriting the trait for a lifetime that the compiler can decide, and the rewrite can break a caller.

## Recommendation

Option A. The compiler writes the bound and its callers' bounds, and a trait that does not need it does not change.

### Evidence

The prototype added one analysis to `src/emit/` and wrote the bounds in `src/emit/items.rs` and `src/emit/types.rs`.

- **Programs that lend `self`.** All 28 stop at `L0605` or fail in rustc today. With the prototype:
  - 18 compile and run. They cover both method shapes, `option` results, `match`, default bodies, one method that calls another, chains of generic functions, recursion and returned closures.
  - 6 are unsafe, and rustc rejects them with `E0502` or `E0515`. The build must report them itself, as step 4 says.
  - 3 fail in rustc through gaps in the prototype: a written lifetime, `(pair self (ref str))`, and a closure called on `self`. Steps 1 and 3 cover them.
  - 1 fails in rustc with `E0621`, because a closure passed to `map` returns a borrow of a second parameter. The same program with a plain function in place of the trait method fails the same way on `main`, so this RFC does not cover it.
- **Fixtures.** `knave emit` prints the same text as `main` for 2,814 of the 2,816 top-level fixtures of `run`, `emit`, `corpus`, `loans` and `check`. The 2 others are the `L0605` fixtures.
- **Tests.** The 243 unit tests under `emit::` pass. The heavy fixture tests did not run.
- **Compile time.** Not measured. The prototype walks every definition again in each round, and the build should not.

### What the build does

1. Extend the check that `L0605` uses today into the table of condition 4. Use that one rule for tied results and for results that are `'static` today.
2. Store, for each trait method, whether it lends `self`, and for each function, the type parameters that take the bound. Emission and the loan check read the same record.
3. Emit the bounds, with a written lifetime where the result has one.
4. Make the ownership checks treat a call of such a method, or of a function with the bound, as lending the argument. A change to the lent text while the result is in use then becomes `L0518`, and a returned borrow of a local becomes `L0510`, as both are for a plain function today. Without this step they reach rustc as `E0502` and `E0515`.
5. Skip the analysis when no trait method meets conditions 1 to 3, and measure the cost on the corpus.
6. Add run fixtures for each row of both tables, check fixtures for `L0518` and `L0510`, and a run fixture for `keep` where nothing lends.

### Which `L0605` help the build removes

The build removes the help that suggests `(ref self)`. `src/emit/problems.rs` writes it in two places, and both go, with their messages and notes:

- `implementor_borrow_in_tied_result`: "take this parameter as `(ref self)` in the trait's signature `...`, so the result can borrow from it"
- `implementor_borrow_in_static_result`: "take this parameter as `(ref self)` in the trait, so the result can borrow from it"

**`L0605` itself stays for one case.** In `(newer (fn (self car) self))`, returning the second car needs its borrow to live as long as the implementor's. The trait's signature has no name for the implementor's lifetime, so no bound can say that. The helps "write `self` in place of `car`" and "build the `car` in a function outside the trait" stay for it. No exception in `AGENTS.md` is needed for the case of this RFC.

### What the build changes in the documents

- **`docs/language.md`, Ownership, the paragraph "A trait signature owns its lifetimes".** The build removes the two `L0605` conditions about a `'static` result and about a by-value `self`. It also removes the sentence that starts "Rust accepts that impl only under a `where Self: 'a` bound". The rule of option A replaces them.
- **The explanation page of `L0605`.** The second and third cases go. The erroneous example compiles after the build, so `newer` replaces it.

### Items this changes

- **rm-cff4** moves this check to the ownership stage and renumbers `L0605`. Its criteria 2129 and 2130 expect the `model-of` program and the two fixtures to keep their errors. This RFC makes `model-of` compile. If rm-cff4 lands first, this build changes those fixtures. If this build lands first, those criteria need new programs. Landing rm-cff4 first is simpler, because step 4 needs the check in the ownership stage.
- **rm-3e67** asks for `L0605` on `(pair c (:model c))` and on a closure called on `self`. Both compile under this RFC, so its criteria 5183 and 5184 should ask for run fixtures instead.
- **rm-664e** gives a trait method and its impls one lifetime record. The answer of condition 4 belongs in that record.

## Decision

Waiting for the project owner. The question is whether the compiler writes `where Self: 'a` when an implementor lends a by-value `self` (option A), or keeps the error (option D).

## Rejected options and why

- **Write the bound on every method of this shape:** it rejects callers that compile today and adds lines to traits that need none.
- **Give the trait a lifetime parameter:** every bound on the trait names a lifetime, and a generic caller that passes a local borrow stops compiling.
- **Keep the error and record an exception:** the compiler can decide this lifetime, and the suggested rewrite can break a caller.

## Rule

[docs/language.md: Ownership](../docs/language.md#ownership)
