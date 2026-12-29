# RFC 0107: A `rust` form states how its new value is lent

**Status:** Accepted
**Date:** 2026-12-27

## Problem

A `(vec ...)` literal passed to a slice parameter emits a vector that nothing needs:

```lisp
(type leaves (fn ((ref (slice (ref str)))) int))
(defn leaves (names) (len names))

(leaves (vec "Leaf" "Ariya"))
```

```rust
leaves(&vec!["Leaf", "Ariya"])
```

Hand-written Rust passes `&["Leaf", "Ariya"]`. Clippy's `useless_vec` flags the vector for 1 to 12 elements. The mode inference turns a written `(ref (vec a))` parameter and an inferred borrowed parameter into `&[T]`, so most calls that pass a literal vector have this shape.

The emitter cannot repair this today:

- It sees the text `vec![{0}, {1}]`. It must not depend on how the prelude writes `vec`, so it cannot look for `vec!`, or for the native named `vec`.
- A `(target "template")` clause is chosen by the type of the `where`'s first type parameter, here the element. Nothing in a clause names the place that the value goes to.
- A generic `&C` parameter that resolves to a vector must keep `&vec![...]`, because an array would change `C`.

Decision rm-5489 chose a second, borrowed rendering on `rust`. This RFC gives its spelling and its rules.

## Options

### A `lent` clause with a view type

```lisp
(rust "vec![{0}, {1}]"
  (where (item) (fn (item item) (vec item)))
  (native vec)
  (lent (ref (slice item)) "&[{0}, {1}]"))
```

```rust
leaves(&["Leaf", "Ariya"])
```

`(lent view "template")` reads as `(text-view lent view "template")` does: the template gives a value of type `view`. The view type tells the compiler where the rendering fits, so the compiler knows nothing about vectors.

### A `lent` clause without a view type

```lisp
(lent "&[{0}, {1}]")
```

The compiler would have to know that the text is a slice. That is a fact of the prelude, stated again in Rust. The clause would also have the shape of a `(target "template")` clause.

### A `lent` clause that leaves out the borrow

```lisp
(lent (slice item) "[{0}, {1}]")
```

The compiler writes the `&`. This is shorter, and a clause cannot state a `mut` view. The text is then an array and not the slice that the clause names, and a rendering that is already a borrow, such as a string literal for `(ref str)`, cannot be written.

### A target clause whose target is the view

```lisp
((ref (slice item)) "&[{0}, {1}]")
```

This has the shape of the clauses that exist, with a second meaning. `((ref str) "...")` would mean "the element is a `(ref str)`" or "the value is lent as a `(ref str)`".

### A kernel form of its own

```lisp
(vec-view (vec item) (ref (slice item)) "&[...]")
```

A row such as `text-view` holds one template. The text of `vec` depends on the number of elements, and the `vec` macro writes it at each call, so no row can state it.

## Recommendation

Take the `lent` clause with a view type.

### The clause

- **Shape.** `(lent view "template")`, at most once, anywhere after the type, as `(native name)` is. It has three parts, so it never reads as a `(target "template")` clause, even in a program with a type named `lent`. Any program may write it, unlike `native`.
- **View.** A shared borrow, `(ref ...)`. It is a type that the compiler's adjustment gives to a shared borrow of the form's result: `(ref (slice a))` for a `(vec a)`, `(ref str)` for an `(own str)`. Any other view would never take effect, and is an error.
- **Names.** The names that the `where` binds are in scope in the view and in the template. The target of a `(target "template")` clause does not see them, so the build must lower the view inside the `where`. The compiler lowers the clause to the template with the form's own type and `view` in place of the result, here `(where (item) (fn (item item) (ref (slice item))))`. This is how `text-view` gets its scheme.
- **Arguments.** The text after its leading `&` passes each argument as the template does, under the rule that clauses follow, or is `L0247`. A text that starts with `&mut` is `L0247` too, because the view is a shared borrow. The two renderings then have the same moves, borrows and evaluation order.

### Where the emitter uses it

The emitter writes the `lent` rendering in place of `&` and the template when all of these hold:

1. The value is an argument of a call of a Knave function, a closure or a trait method, whose parameter types the emitter writes itself.
2. The argument is the `rust` form itself or a call of it. A local, an `owner` binding, an `if`, a `match` or a block keeps its value.
3. The argument is passed by a shared borrow, whether the compiler adds it or the source writes `(ref (vec ...))`.
4. The parameter's declared type, after mode inference, is a shared borrow of the view's own type, here `(ref (slice ...))`. The element may be a type parameter. The whole referent may not.
5. The rendering is a literal, or `&` before an array or a tuple. The parts are placeholders alone, literals, and arrays and tuples of these at any depth, with each placeholder once and in order. A part that holds no placeholder may be any new value, such as `String::new()`, and so may the whole text after the `&`.

A placeholder inside a call, a method call, a macro, an operator, a cast, an index, a field, a block or a borrow of its own keeps the template, whatever the type of its argument. The text does not show whether `{0}.trim()` or `{0}.to_uppercase()` returns a borrow of its argument. The ownership checks see an owned value, so they would miss such a borrow, and rustc would refuse a call that also changes or moves the argument. A placeholder that repeats or is out of order would need a temporary that dies before the call.

The table leaves out the type suffix that a number literal can take, as in `1_i64`.

| Parameter | Emitted parameter | `(f (vec 1 2))` |
|---|---|---|
| `(ref (slice int))` | `&[i64]` | `f(&[1, 2])` |
| `(ref (vec int))`, or inferred and only read | `&[i64]` | `f(&[1, 2])` |
| `(ref (slice a))` | `&[A]` | `f(&[1, 2])` |
| `(ref c)`, where `c` is a vector at this call | `&C` | `f(&vec![1, 2])` |
| `(vec int)`, owned | `Vec<i64>` | `f(vec![1, 2])` |

The length and the kind of the elements do not matter. Clippy is silent from 13 elements on, but a rule that changes at 13 would follow the lint and not the language. An empty `(vec)` takes `(lent (ref (slice item)) "&[]")` for the same reason.

**The argument of a `rust` template keeps its vector.** The Rust text decides what surrounds the placeholder, and the emitter cannot know that Rust coerces an array to a slice there. A method receiver, as in `vec![1, 2].iter()`, has no `&` to replace. Clippy flags some of these receivers. They are outside this design.

**A tail call that becomes a loop keeps its vector**, because it assigns the parameter and makes no call.

### How it meets the other parts of `rust`

- **`(target "template")` clauses.** A target clause is chosen by a type and `lent` by a place, so they are independent. Where the place takes the `lent` rendering, the emitter uses it whichever target clause the call chooses. It must compile for every type that the bounds admit, as the template must. A `lent` clause needs no type parameter to choose by, so `L0246` does not apply to it, and an inline form may have one, where a target clause is `L0603`.
- **`(native name)`.** The native stays the operation. The interpreter ignores `lent`, because both renderings give the same value.
- **`text-view`.** A `text-view` row converts a value of lent text that already exists, and holds for a type across the program. A `lent` clause builds a new value in another way, and holds for one form. They never apply to one argument: a row takes a `(ref (own str))`, alone or inside one type, and places a call around it, while a `lent` clause replaces the form that builds the value. A form whose result is `(own str)` may have `(lent (ref str) ...)`, where only a text without a placeholder takes effect, such as the literal `"\"hello\""`. This design does not move the `str` macro to it.
- **Ownership.** The choice is made in the emitter, after every ownership check. The checks see an owned value with a shared borrow, as today. `(local kept (head (vec 4 5)))` still emits `let owner = vec![4, 5];`, because the `owner` binding replaces the argument first.

### The Rust it relies on

- `&vec![a, b]` and `&[a, b]` are both temporaries that live to the end of the statement, and drop their elements at the same point and in the same order.
- Rust also promotes a constant array to `'static`, so an array compiles wherever the vector did.
- `&[T; N]` coerces to `&[T]` at an argument whose parameter is written `&[T]`, also when `T` is a type parameter that this argument fixes.

### Prototype

A prototype on main at 29b813cb1 added the clause to `vec` and chose it in `ExpressionEmitter::call_argument`. Every row of the table above but the last, which it did not run, emitted as shown. So did owned strings, floats, nested vectors, 13 elements, a written `(ref (vec ...))`, a closure, two literals in one call, and an argument that a `call_argument_0` temporary holds. rustc accepted each of these, and clippy reported no `useless_vec` on them. The fixtures `one_type_helpers` and `associated_types`, whose generic `&C` calls keep `&vec![...]`, passed with no change.

The prototype did not cover trait methods, the empty vector, a form bound by a `def`, or the errors. A Rust probe shows that rustc and clippy accept `&[1, 2]` at a trait method and `&[]` at a slice parameter.

It showed two facts that the build must handle:

- A clause's type does not see the names of the `where` today: the clause above was `L0201`, "cannot find type `item`", until the prototype lowered it with the form's type.
- The comparison of `L0247` refuses `&[{0}, {1}]` beside `vec![{0}, {1}]`, because a `&` makes it no plain expression. It accepts `[{0}, {1}]`.

### Text for `docs/language/kernel-forms.md`

The shape of `rust` in the table becomes `(rust "template" type (native name)? (lent view "template")? (target "template")...)`, and its positions gain: "lent: a shared borrow type and a Rust template, anywhere after the type."

This text records why the prelude cannot express the clause:

> `lent` belongs to the `rust` kernel form because only the compiler knows the type of the parameter that a new value is lent to, after mode inference chooses `&[T]` for it. A prelude macro sees the elements of `(vec 1 2)` and not the call around it, and a prelude function would take the vector already built.

`docs/language/rust-templates.md` gains a "Lent rendering" section with the rules of "The clause", "Where the emitter uses it" and the target clauses above.

### Build criteria

1. `(rust "template" type (lent view "template"))` is accepted in any module, inline or under a `def`, with or without `native` and target clauses, and the names of the `where` are in scope in the view.
2. An emit fixture passes `(ref str)`, owned text, `int`, nested and 13-element literals, and an empty `(vec)`, to parameters written `(ref (slice a))` with a concrete and with a generic element, written `(ref (vec int))`, and inferred. Each call emits `&[...]`.
3. The same fixture covers a trait method, a closure and a written `(ref (vec 1 2))`, which emit `&[...]`.
4. The same fixture holds a generic `&C` call, an owned parameter, an `if` argument, a `rust` template argument, and a returned borrow that needs an `owner` binding. Each keeps `vec![...]`.
5. A run fixture passes elements whose construction prints, and shows the evaluation order of the source.
6. An emit fixture shows a program's own `rust` form, bound by a `def` with a target clause and a `lent` clause, that takes the `lent` rendering at a parameter of its view and the target clause elsewhere.
7. Check or expand fixtures cover each error: a second `lent` clause and a clause of another shape, `L0210`; a view that is not a shared borrow, or that a borrow of the result never meets, a new code with its explanation; a rendering that passes arguments unlike the template, `L0247`; and a name that the `where` does not bind.
8. The emitter and the checker name neither `vec` nor `vec!` for this rule.
9. `cargo xtask coverage emitted-lints` passes in CI over the new emit fixture with no allowance for `useless_vec`.
10. `docs/language/kernel-forms.md` and `docs/language/rust-templates.md` hold the text above, and `docs/language/adjustment.md` agrees with it.

## Decision

The project owner chose a `lent` rendering on `rust` in decision rm-5489 on 2026-12-14. The owner accepted the `(lent view "template")` clause, whose view type holds the borrow, and the rules of this RFC in decision rm-ef96 on 2026-12-28.

## Rejected options and why

- **A `lent` clause without a view type:** the compiler would have to know which Rust type the text has.
- **A `lent` clause that leaves out the borrow:** the text would not have the type that the clause names, and a rendering that is already a borrow could not be written.
- **A target clause whose target is the view:** one shape would have two meanings.
- **A kernel form of its own:** one row cannot hold a text that depends on the number of elements.
- **Recognize `vec!` or the native `vec` in the emitter:** the compiler would depend on how the prelude writes a form, and a program's own forms would not benefit.
- **Rewrite the argument before the ownership checks, as `TextRewrite` does for a text literal:** the argument would become a borrow with no owned value behind it, so the compiler would no longer see a temporary that needs an `owner` binding.
- **Keep `&vec![...]`:** decision rm-5489 rejected it.

## Rule

[docs/language/rust-templates.md: Lent rendering](../docs/language/rust-templates.md#lent-rendering)
