# Adjustment

## Adjustment

Wherever a value meets an expected type, the compiler adds one borrow, removes extra borrows, copies a Copy value of 16 bytes or less out of a borrow, or shrinks a borrow's referent from a vector to its slice, or a shared borrow's referent from `string` to `str`.

A vector or map where the expected type is `(iterator a)` is iterated: the compiler writes `.iter()`, yielding `(ref a)` for a vector and `(pair (ref key) (ref value))` for a map.

A vector yields copies instead, by `.iter().copied()`, when the expected item is a Copy type that the vector's elements are, the open type of number literals, or a type parameter whose traits require `copy`, such as `number`.

It also yields copies of Copy elements when the expected item is still unknown and the same call changes a vector of that item, so `(extend! years (vec 2020))` on an empty `years` adds integers and not borrows.

A function whose parameter has no written type counts as changing the vector when its inferred mode is `mut`, so a helper copies where it would with that type written.

An empty vector passed where the items are borrows, as in `(iterator (ref t))`, lends its items and stays a vector of `t`.

Elements from number literals are any number type their literals allow, also inside an element such as `(pair 1 2)`.

A part of the type that only one side knows, as with `none`, takes the other side's type, so `(extend! scores (vec none))` on a `(vec (option int))` copies too.

If neither side knows it, the elements do not count as Copy.

`(sum scores)` emits `sum(scores.iter().copied())`, and with a `(iterator (ref str))` parameter, `(count-long names)` on a `(vec (ref str))` emits `count_long(names.iter().copied())`.

It never clones.

The compiler writes each adjustment in the emitted Rust, except the slice and `str` ones: Rust's deref coercion already makes `&Vec<T>` meet `&[T]`, `&mut Vec<T>` meet `&mut [T]` and `&String` meet `&str`, so no syntax changes.

A new value that a call lends to a parameter is the exception: the `rust` form that builds it can state a [lent rendering](rust-templates.md#lent-rendering), so `(leaves (vec "Leaf" "Ariya"))` emits `leaves(&["Leaf", "Ariya"])` where `leaves` takes a slice.

A closure's result is not a coercion site in Rust, so a closure whose `(ref string)` result meets `(ref str)` calls the prelude's `as-str`: with a `(fn ((iterator (ref user))) (iterator (ref str)))` signature, `(map users :name)` emits `users.map(|value: &User| value.name.as_str())`.

The first of several arguments that share a type variable is not a coercion site either, because Rust fixes the variable from it. So a written `ref` of a `string` that shares a type variable with a `(ref str)` argument calls `as-str` too.

The compiler views the borrow at every position, so the order of the arguments never changes the emitted Rust: `(> (ref model) "Civic")` and `(> "Civic" (ref model))` emit `model.as_str() > "Civic"` and `"Civic" > model.as_str()`.

The slice adjustment lets a vector parameter that no use needs as a vector take a slice, and the `str` adjustment lets a read-only `string` parameter take `&str`.

A written `(ref string)` parameter that the body only reads as a view takes `&str` as well, so `(type same-name (fn ((ref box) (ref string)) bool))` emits `fn same_name(b: &Box2, name: &str) -> bool`.

Such a parameter stays `&String` in each of these cases:

- It is a parameter of a function used as a value anywhere but as the argument of a `defn` parameter written with a function type.
- It is a parameter of a trait method.
- Its text reaches a place that needs owned text, as `(clone name)` does.
- Its text leaves the body, as a returned parameter does.
- Its text reaches a local, an option such as `(some name)`, or another function's parameter.

The function's callers never decide it.

A `str` of literal parts only, such as `(str "a")`, passed to a parameter that takes `&str` this way passes the literal itself, so `(same-name b (str "a"))` emits `same_name(&b, "a")` with no `to_string`.

A function passed to a `defn` parameter written with a function type, a positional `->` constructor call included, whose parameter takes `&str` this way, is wrapped in a closure, as [Function values](arguments.md#function-values) says, so `(->checker plum?)` and `(kept plum?)` pass `|argument: &String| is_plum(argument)`.

A function passed to a `rust` form, such as `(map (iter names) plum?)`, or to a `defn` parameter whose type is a type variable, or named directly as the value of a local or of a labeled constructor field, as `(->checker :test plum?)`, keeps its parameter `&String`.

Where such a parameter shares a type variable of a call with lent text, the lent argument takes the view that a `text-view` row states for its type, and the variable takes `str`, because Rust fixes a type parameter from every argument and coerces none of them.

`(< name (:name f))` emits `name < f.name.as_str()`, and `(same? name (:name f))` over `(where ((a eq)) (fn ((ref a) (ref a)) bool))` emits `is_same(name, f.name.as_str())` with `A: ?Sized`.

An `option` of lent text in such a group takes `.map(String::as_str)`.

Owned text in the group, such as another `string` parameter, a payload or a function result that a parameter holds, an enum payload, a trait method's result, or the clone of a parameter that stays `&String`, leaves the call as it is and keeps the parameter `&String`.

The exception is a variable that is the whole type of each of the group's parameters. Then each owned side takes the view too, whatever traits the variable has, because one variable makes every argument one Rust type.

An argument at a parameter that does not mention the variable, such as a `(ref page)` beside two owned texts, is not in the group and places no view.

With `q` such a parameter, `(< (clone r) q)` emits `r.clone().as_str() < q`, while `(= (clone r) q)` emits `r.clone() == *q`, because `=` gives each side its own type variable.

`(add x 2)` with `x : (ref int)` passes where Rust's generic `add(x, 2)` fails, because the compiler writes the `*`.

[Call sites](arguments.md#call-sites) and [Dereferences](arguments.md#dereferences) give the details.

A written `ref` or `mut` is not adjusted: it meets a parameter with a written type as written, and a parameter with no written type as the mode its body infers.

A written `deref` removes exactly one borrow.

A result that is still a borrow meets its expected type by the rule of [The four places](#the-four-places): the compiler adds one borrow, removes borrows, or copies a Copy value out, and does not iterate it.

So with `y : (ref (ref int))`, `(> (deref y) 2020)` emits `**y > 2020`, as `(> y 2020)` does, and `(let ((year int) (deref y) total 0) ...)` emits `let year: i64 = **y;`.

Any other result of a written `deref` is not adjusted.

## Bare text

A bare `str` states no representation, and the compiler holds bare text as a view.

A `str` parameter is always borrowed, a parameter of a closure bound by `local` included, so `(let (build (fn (make) (->car make 2025))) ...)` takes `make` as `&str`, and a function whose result is a `str` returns `(ref str)`.

A bare `str` or `(slice a)` as a type argument in a `type` signature, a parameter's type, a binding's type or a `the`, as in `(the (vec str) (vec))`, is `L0474`, because Rust stores no value without a size in another type.

`(box str)` is allowed, because a `rust-type` parameter marked `unsized` takes such a type.

## The four places

A value meets an expected type in four places:

- an argument
- a return value
- an annotation
- a function passed as a value

At each of them, the compiler adds one borrow, removes borrows, or copies a Copy value out of a borrow. It never clones. It decides each adjustment after inference, when every type is known.

- The rule applies to the outer reference only. `(vec (ref person))` never becomes `(vec person)`.
- A `(ref (vec a))` value meets a `(ref (slice a))` type as Rust's deref coercion does. The compiler writes no new syntax, except where a [lent rendering](rust-templates.md#lent-rendering) builds the value. A `(mut (vec a))` value meets a `(mut (slice a))` type the same way.
- A vector parameter takes the slice when no use needs the vector, as Clippy's `ptr_arg` asks of hand-written Rust.

  A shared vector parameter, inferred or written as `(ref (vec a))`, takes `(ref (slice a))`, and a mutable one, inferred or written as `(mut (vec a))`, takes `(mut (slice a))`.

  A written reference keeps its kind and its lifetime: only its referent shrinks.

  A use that passes it to a parameter that keeps its vector, makes a written `mut` borrow, owns the value, calls a vector-only function such as `push!`, or uses it in any other position keeps the vector.

  `set!` on an element changes a vector through its slice, so `(set! (at years 0) year)` lets `years` take `(mut (slice int))`.

  `set!` on the whole parameter replaces the vector, so `(set! years (vec 2020))` keeps `(mut (vec int))`.

  `iter` reads a vector through its slice, so `(for-each (iter cars) show)` lets `cars` take `(ref (slice car))`.

  A trait method's vector parameter takes the slice in the trait and in every impl only when no impl and no default body keeps the vector, so the declaration and every impl agree, and a method passed as a value keeps the vector.

  A `let`-bound closure's borrowed vector parameter shrinks by the same rule, unless the closure is used as a value or its binding is annotated.

  An inferred `string` parameter takes `str` when no use needs the owned string.

- A borrowed value whose type inference has not fixed never becomes `str` or a slice, which no variable or vector can hold. Where it meets a borrow of one, it becomes that borrow, so `(vec "Leaf" "Ariya")` passed to an unannotated function that compares each item with `"Leaf"` takes `&[&str]`.
- In a generic slot, a borrowed Copy value of 16 bytes or less is copied. A larger value stays borrowed. Parameter modes use the same limit.
- A function's result can be a call that passes an option of a borrow and then, as a by-value default of the same type parameter, one of the function's own parameters. The option then gives its Copy value of 16 bytes or less out, because a borrow of the parameter could not leave the function.

  `(defn first-or (xs d) (unwrap-or (get xs 0) d))` over a `(vec int)` emits `xs.get(0).copied().unwrap_or(d)` and returns `int`.

  Every other call keeps the option's borrow, so `(unwrap-or (first xs) 0)` emits `xs.first().unwrap_or(&0)`.

  So does a call whose written result is a borrow, whose default comes first, or whose type parameter another parameter mentions.

  A value that is not Copy stays borrowed, so the same `first-or` over a `(vec string)` with a `d` it owns is `L0510`.

- An unwritten parameter compared with a borrowed Copy item of 16 bytes or less takes the value, as `floor` in `(defn recent (years floor) (count (filter (iter years) (fn (y) (> (deref y) floor)))))` takes `int` when `years` holds `int`.

  A function used at one type is checked again at that type, so the rule holds when only the call fixes the item type.

  A parameter that the second check leaves open takes the pinned item type, or the pinned borrow when the body borrows it, so the function stays concrete.

  A larger or unknown item keeps the parameter borrowed.

  The second check decides a borrowed Copy result the same way, from the body: `(defn hello (x) (:name x))` reads the `a` field of `(boxed a)` as `(ref a)`, and called only with a `(boxed int)` it returns `int`, as a written `int` result does.

- A written `ref` or `mut` turns the rule off for that value, and so does a written `deref` whose result is not a borrow.

  The compiler reports a mismatch as written.

  A written `deref` of a Copy value that meets a template's `(ref T)` parameter, as each part of `println` and `prn` is, is borrowed there, so `(println (deref (at items 0)))` emits `println!("{}", items[0])` and `(prn (deref (at items 0)))` emits `crate::rt::Shown(&items[0])`.

  At any call, the borrow of a `deref` of a `ref` value is that value, so `(prn (deref counted))` emits `crate::rt::Shown(counted)`, and `(peek (deref y))` in a closure whose `y` is unknown at the call emits `peek(y)`.

  A `deref` of a `mut` value keeps its `&*`.

- A `mut` borrow always takes the original place, never a copy or a temporary.

## Other effects of adjustment

- If a function passed as a value needs an adjustment of its parameters, the compiler wraps it in a closure.
- If a body copies a generic parameter, the compiler infers the parameter's `copy` bound.
- If the name of a function that changes an argument does not end with `!`, `knave lint` warns, `L0804`. When a `set!` of a whole parameter caused the warning, a label points at the `set!` and a second help names the binding that keeps the change inside the function, `(let (x x) ...)`, or `(let (x (clone x)) ...)` for a value that is not Copy. The emitted Rust drops the `!`.
- `deref` copies a Copy value out of a borrow.

  A `deref` whose result is still a borrow, as `(deref y)` on a `(ref (ref int))` is, removes its one borrow and leaves the rest to the rule.

  A `deref` whose result type is still unknown at the call, as in a closure bound by `local` before its use, waits for that type, so `recent?` in `(let (recent? (fn (y) (> (deref y) 2020))) ...)` passed to `filter` emits `|y: &&i64| **y > 2020`.

- A command prints each function's inferred signature, so that a `type` form can pin it.

Rust adjusts a receiver's references automatically, but knave has no receivers, so the rule covers every call. A Copy value of 16 bytes or less travels in registers, so copying it costs no more than borrowing it.
