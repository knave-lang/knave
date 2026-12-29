# Template argument order

A Rust template runs its arguments in the order that Rust gives its text. For two texts, the emitter binds an argument to a `call_argument_N` local before the text, so that the call runs its arguments left to right. Every other text runs as Rust orders it, or is refused by rustc.

## The two texts

- **A method call on the `mut` argument**, in which every other argument is a plain `{N}` or an `{index N}`, such as `{0}.push({1})` and `{0}.insert({index 1}, {2})`.
- **An assignment to an element of the `mut` argument** at an `{index N}`, such as `{0}[{index 1}] = {2}`.

The rule is the same for a template of the prelude and of a program. The text holds nothing else, and names its arguments in the order of the parameters, each one once. So `{0}.push({1});`, `{0}.insert({1} as usize, {2})`, `{0}[{1}] = {2}` and `Vec::push({0}, {1})` are other texts.

## Method calls

An argument that changes the place of the `mut` argument runs first, so `(push! v (grow! v))` emits `{ let call_argument_1: i64 = grow(&mut v); v.push(call_argument_1); }`. An argument that only reads the place stays in the text, so `(push! v (len v))` emits one line.

An argument runs first only if rustc surely refuses the text as written. Both of these conditions hold for such a call:

- The argument calls a function or a trait method that takes, by `mut`, a place that overlaps the place of the `mut` argument.
- Each argument of the call holds, at any depth, only literals, names, fields, a `ref`, `mut` or `deref` of these, and calls of functions, trait methods and prelude templates.

So `(push! v (+ 1 (grow! v)))` binds its argument. Every other form, such as a `set!`, a `do`, an `if`, a `match`, a `loop`, a closure, an enum case, an inline `rust` value, or a name or a call of a `rust` template of the program, keeps the call as written. Rust accepts some of those calls:

- With `{0}.unwrap_or({1})`, Rust moves `o` before `(do (set! o none) (str "new"))` assigns it again, so the call uses the old value.
- With `{0}.truncate({1})`, an argument can change `v` on a path that ends the process, because the method never runs on that path.

Two places overlap if they are the same place or if one is a part of the other:

- An argument that changes a place that overlaps the place of the `mut` argument runs first, as in `(push! (:items b) (grow-bag! b))`.
- An argument that changes another field stays in the text, so `(push! (:items b) (bump! (:count b)))` emits `b.items.push(bump(&mut b.count))`.

An argument that uses the place of another earlier `mut` argument runs first under the same condition on the arguments, as `(len w)` does in `(join! v w (len w))` with `{0}.join({1}, {2})`.

When an argument is bound, an earlier one is bound ahead of it in each of two cases:

- The two use overlapping places, and either of them changes or moves its place.
- The two can each have an effect that a program observes.

## Assignments

Rust evaluates the assigned value before the index, so the index is bound first in each of three cases, and the value stays in the text:

- The index changes the place of the `mut` argument.
- The index and the value use overlapping places, and either of them changes or moves its place.
- The index and the value can each have an effect that a program observes.

So `(put-at! v (said 0) (said 7))` emits `{ let call_argument_1: i64 = said(0); v[crate::rt::index(call_argument_1)] = said(7); }`, and `(put-at! v 0 (grow! v))` emits one line.

## Effects and moves

A changed value, output, input and a panic are effects that a program observes. A literal, a global that holds a literal or a function, a read of a local or a field, a comparison of numbers and arithmetic on floats have no such effect. Integer arithmetic can panic. A global with a computed value, an inline `rust` value and a call of any other function each count as an effect.

An argument moves a place at any depth, such as in a `local` of a `do`, in a branch or in a closure that takes the value. A use of a value that Rust copies moves nothing.

## The block

The `let` of a bound argument writes the argument's type. A number literal, `none` or an empty `vec` in the value then takes that type.

If the result type of the call is `unit`, the block ends the text with `;`. A text such as `{0}.insert({1}, {2})` can return a value that the call drops.

## Limits

A `set!` of an element binds an index first only if the index changes the place, or if the index and the value use overlapping places and either of them changes or moves its place.

A call with one of the two texts binds no argument in each of these cases:

- The type of the result, or of an argument that would be bound, may hold a borrow.
- The signature ties the result to an argument that would be bound, as a written lifetime or a type variable of both does.
- An argument that would be bound moves a place that overlaps the place of a `mut` argument.
- The text calls a method on a value that Rust may copy, such as an `int`, an `(option int)`, a `(box int)`, a `ref` or a Rust type of the program. With `{0}.pow({1})`, Rust copies the number before `{1}` changes it.

These types surely hold no borrow:

- a number, `bool`, `char`, `unit` and `string`
- a type parameter of the enclosing function
- an `option`, a `result`, a `pair`, a `vec`, a `box`, a `sorted-map` or a `hash-map` that holds only such types
- a struct or an enum that holds only such types

Every other type may hold a borrow, such as a `ref`, a `str`, an iterator, a function, a boxed trait and a Rust type of the program.
