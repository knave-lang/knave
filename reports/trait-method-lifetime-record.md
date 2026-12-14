# One lifetime record for a trait method and its impls

Roadmap item rm-053b, from rslisp item 119, with the E0276 variant from report 353 on rm-ccc0.

## Question

A trait method takes a function parameter. One impl calls the function with a local borrow, so the trait elides the function's lifetimes. Another impl returns the function's result, so that impl names its own `'a`. rustc reports E0195. Should the trait's record override the impl's fallback? And what does a receiver method emit when the items of its iterator parameter flow to the result?

## Decision

**The trait's record decides the signature of the trait method and of every impl.** An impl never falls back to a lifetime that only its own body needs. The record follows three rules.

1. A position that some body calls with a local borrow stays elided in the trait and in every impl.
2. A position that some body lets flow to the result takes the shared `'a` when elision cannot tie the result to it. Elision fails when the trait has a borrowed receiver behind which a borrowed argument hides, when a flowing position hides its borrow from elision, or when the method has no receiver and more than one borrowed position is left after rule 1. The trait and every impl then put `'a` on the same positions, whether or not each impl's own body lets them flow.
3. Otherwise every position is elided, in the flowing impl too.

An impl may still name the shared lifetime `'b` when its implementor holds `'a`. rustc matches the lifetimes by position, so the name does not matter.

Rule 1 holds because rustc checks every call against the trait's signature, not the impl's. A flowing impl gains nothing from a signature that is wider than the trait's, and a body that returns the function's result still compiles when the function is higher-ranked. The body picks the lifetime of each call.

## Probes

Each probe shares these two structs.

```lisp
(defstruct car
  :make (ref str)
  :year u16)

(defstruct depot
  :size u16)
```

`b` is the shape of the item. `depot`'s body returns the constructor's result, and `car`'s body calls the constructor with a borrow of `self`.

```lisp
(trait garage
  (build (fn ((fn ((ref str) u16) car) (ref self)) car)))

(impl garage depot
  (build (constructor lot)
    (constructor "Nissan" (:size lot))))

(impl garage car
  (build (constructor c)
    (constructor (:make c) (:year c))))
```

`d` is `b` with a local borrow in `car`'s body:

```lisp
(let (label (str "copy of " (:make c))
      made (constructor (ref label) (:year c)))
  (->car "Copy" (:year made)))
```

`c` adds a `(ref str)` argument, `name`, before `(ref self)`. `depot` returns `(constructor name (:size lot))`, and `car` keeps `b`'s body. `e` is `c` with `d`'s local borrow in `car`'s body. This is the E0276 variant from report 353.

Each `main` calls `(build ->car lot)`, or `(build ->car "Nissan" lot)` for `c` and `e`, and prints the car.

## Today's output

| Probe | Trait | Flowing impl (`depot`) | Other impl (`car`) | rustc |
| --- | --- | --- | --- | --- |
| `b` | elided | `fn build<'a>(constructor: impl FnOnce(&'a str, u16) -> Car<'a>, lot: &Depot) -> Car<'a>` | elided | E0195 on `depot` |
| `d` | elided | the same as `b` | elided | E0195 on `depot` |
| `c` | `fn build<'a>(_: impl Fn(&'a str, u16) -> Car<'a>, _: &'a str, _: &'a Self) -> Car<'a>` | `'a` on `constructor` and `name` | `fn build<'b>(constructor: impl FnOnce(&str, u16) -> Car<'_>, name: &str, c: &'b Self) -> Car<'b>` | E0195 on `car` |
| `e` | the same as `c` | the same as `c` | `fn build<'b>(constructor: impl FnOnce(&str, u16) -> Car<'_>, name: &str, c: &Self) -> Car<'b>` | E0276 on `car` |

Two mismatches cause these errors.

- In `b` and `d`, the trait elides, but `depot`'s impl falls back to `method_signature_lifetime` on its own body and names `'a`.
- In `c` and `e`, the record elides every position, since no single flowing position hides its borrow. The trait declaration still needs `'a` for its two borrowed inputs, so the trait names `'a` everywhere, even on the constructor that `car` calls with a local borrow. `car`'s impl drops `'a`.

## Output under the decision

A prototype made two changes in `src/emit/`, which this report does not commit.

- `ItemEmitter::impl_method` takes its fallback lifetime from the trait declaration, through `inferred_lifetime_for_method`, instead of from the impl's own body.
- `MethodElisions::lifetimes_in_bodies` shares the flowing positions when the method has no receiver and the borrowed positions left after rule 1 are more than one.

`b` and `d` (trait and both impls elided; rustc accepts both and they print `Nissan 3`):

```rust
trait Garage {
    fn build(_: impl Fn(&str, u16) -> Car<'_>, _: &Self) -> Car<'_>;
}

impl Garage for Depot {
    fn build(constructor: impl FnOnce(&str, u16) -> Car<'_>, lot: &Depot) -> Car<'_> {
        constructor("Nissan", lot.size)
    }
}

impl<'a> Garage for Car<'a> {
    fn build(constructor: impl FnOnce(&str, u16) -> Car<'_>, c: &Self) -> Car<'_> {
        constructor(c.make, c.year)
    }
}
```

`e` (the constructor elided, `'a` on `name`, the result and, in `c`, on `self` too; rustc accepts `c` and `e` and both print `Nissan 3`):

```rust
trait Garage {
    fn build<'a>(_: impl Fn(&str, u16) -> Car<'_>, _: &'a str, _: &Self) -> Car<'a>;
}

impl Garage for Depot {
    fn build<'a>(
        constructor: impl FnOnce(&str, u16) -> Car<'_>,
        name: &'a str,
        lot: &Depot,
    ) -> Car<'a> {
        constructor(name, lot.size)
    }
}

impl<'a> Garage for Car<'a> {
    fn build<'b>(
        constructor: impl FnOnce(&str, u16) -> Car<'_>,
        name: &'b str,
        c: &Self,
    ) -> Car<'b> {
        let label = format!("copy of {}", c.make);
        let made = constructor(&label, c.year);
        make_car("Copy", made.year)
    }
}
```

In `c`, `car`'s body returns a borrow of `c.make`, so `self` flows too, and the trait reads `fn build<'a>(_: impl Fn(&str, u16) -> Car<'_>, _: &'a str, _: &'a Self) -> Car<'a>`.

The prototype changes no snapshot among the 175 emit and run fixtures whose names hold `trait`, `method`, `impl`, `flowing` or `lifetime`. Two earlier drafts of the prototype widened signatures that compile today. One put `'a` on every borrowed position of the record, which tied `&self` to `'a` in `trait_lifetimes`. The other put `'a` on every position of an impl that takes its lifetime from the trait, which tied `lot` and `_` to `'a` in `closure_function_parameter_method_lifetime` and `impl_method_lifetimes`. The decision keeps `'a` to the flowing positions, so a caller keeps today's freedom.

## A receiver method whose iterator items flow to the result

```lisp
(defstruct depot
  :name (ref str))

(trait lister
  (longest
    (fn ((ref self) (iterator (ref str)))
      (ref str))))

(impl lister depot
  (longest (lot names)
    (unwrap-or (max-by-key names (fn (n) (len n))) (:name lot))))
```

| Probe | Body | Emitted trait and impl | rustc |
| --- | --- | --- | --- |
| `f` | the items or `(:name lot)` | `fn longest<'a>(&'a self, _: impl Iterator<Item = &'a str>) -> &'a str;` and the impl with `'b` in each place | accepts, prints `Ariya` |
| `g` | the items or `"none"` | `fn longest<'a>(&self, _: impl Iterator<Item = &'a str>) -> &'a str;` and the impl with `'b` | accepts, prints `Ariya` |
| `h` | `f`'s `depot` plus a `yard` impl that returns `(:label y)` | both impls `fn longest<'b>(&'b self, names: impl Iterator<Item = &'b str>) -> &'b str` | accepts, prints `Ariya` and `South` |

The compiler on `main` and the prototype emit the same Rust for all three, and rustc accepts it. No item is filed. Two iterator parameters that both reach the result stay with rm-088f.

## Build item

Build the decision. Its emit and run fixtures are `b`, `c`, `d` and `e`, and the build should also check that `f`, `g` and `h` keep their output.
