# Collections

## Collections and iterators

`len` takes any `sequence`, a trait backed by `Sequence` in the runtime and implemented for `String`, `str`, `(vec a)`, `(slice a)`, `(sorted-map k v)`, `(hash-map k v)` and a reference to any of them.

`empty?` tests the same trait.

`contains?` takes a `string`, a `str`, a vector or a slice through the `contains` trait, whose second type is the part it looks for: a `(ref str)` in text, an item in a vector or a slice, which implements `partial-eq`.

It emits `text.contains(&part)` and `items.contains(&item)` and moves neither argument, and a function generic over the trait calls `crate::rt::Contains`.

`join` takes a borrowed vector or slice of `string` or `(ref str)` items, through the `joinable` trait, and emits `names.join(", ")`.

An iterator does not implement `joinable`, so `(join (split text " ") ",")` is `L0404`, whose help writes the `collect` that allocates the vector.

`starts-with?` takes a `string`, a `str` or a reference to either, through the `prefixed` trait, and a `(ref str)` prefix, so a `string` prefix is written `(as-str prefix)`.

It emits `text.starts_with(prefix)` and moves neither argument.

`sort!`, `sort-by!`, `max-by-key`, and `max` and `min` over an iterator take the `ord` trait, which lists the same implementors as `partial-ord`, except `f32` and `float`.

The argument count picks the meaning of `max` and `min`, as it does for `reduce`.

One argument is an iterator, and the result is an `option`.

Two or more arguments are values of one type that implements `partial-ord`, and a longer call nests: an `ord` type emits `std::cmp::max(a, b)`, `f32` and `float` emit `f32::max(a, b)` or `f64::max(a, b)`, so `(max 1.0 2.0)` is `2.0`, and a generic parameter that lacks `ord` emits `crate::rt::max(a, b)`, which returns what those return, on equal values and on NaN alike.

`min` is the same with its own names.

`max` and `min` as values are the iterator functions.

A two-argument `sort!` takes an order: a written `<` sorts ascending, as `(sort! v)` does, and a written `>` sorts descending, so `(sort! v >)` emits `v.sort_by(|left, right| right.cmp(left))`.

Any other second argument is a comparator of type `(fn ((ref a) (ref a)) int)`, which sorts as in Clojure: a negative result puts the left value first.

`parse` takes a `from-str` target and returns `(result target (parse-error target))`, and emits `text.parse::<target>()`.

`parse-error` is the associated type `Err` of `from-str`, so `(parse-error int)` is `parse-int-error` and emits `std::num::ParseIntError`, and `(parse-error target)` on a type parameter emits `<Target as std::str::FromStr>::Err`.

The prelude exports each value of `parse-error`: `parse-bool-error`, `parse-char-error`, `infallible`, `parse-int-error` and `parse-float-error`.

Every `parse-error` a target names implements `display`, `debug`, `show`, `clone`, `partial-eq` and `eq`, as Rust's types do, so `(str reason)` and `(prn reason)` print it and a struct or enum that holds one can compare and clone.

`infallible` also implements `copy`, `hash`, `partial-ord` and `ord`, as Rust's `Infallible` does.

An iterator is lazy, as in Rust, so `(reduce (range 1 1000001) 0 (fn (total n) (+ total n)))` repeats work without recursion. `reduce` with an initial value emits `.fold(initial, step)`, and without one it emits `.reduce(step)`, which returns an `option` that is `none` for an empty iterator. `(vec 1 2 3)` emits `vec![1, 2, 3]`, and `(vec)` emits `Vec::new()`.

`sorted-map` builds a `BTreeMap` from key and value pairs, and `(sorted-map)` is empty.

Its keys implement `ord`, and its entries iterate in key order.

`hash-map` builds a `HashMap` the same way; its keys implement `hash` and `eq`, and its iteration order is not fixed.

`into-sorted-map` and `into-hash-map` collect a vector of pairs.

`get` returns `(option (ref value))`.

A key may query its own map, and a `str` may query a `string` key.

A key that is a reference may be queried by a value of the type it borrows.

A `(slice a)` may query a `(vec a)` key, and a value may query a key that is a `box` of its type.

The rows of the prelude's `borrow` trait state what a key lends.

A `box` of a key, or a reference to one, may query a map whose keys lend no other type, because Rust dereferences the argument.

A name that holds a query behind several references passes one, so a `filter` closure may query a map by its parameter, but a written `(ref r)` passes each layer.

A number literal that queries a map takes the type of the map's keys when that is a number type, a float never makes integer keys floats, and a query of another type is `L0404`.

The compiler does not know what a `rust` type of the program dereferences to, so it leaves a query with such a type to rustc while a number literal in the query or the key has no type yet.

`keys` and `vals` return iterators of references, and `iter` returns an iterator of `(pair (ref key) (ref value))`.

`update` removes the value or uses the default, applies its function, inserts the result and returns the map, so no value is copied.

`assoc` inserts a key and returns the map.

`set!` on `(at m k)` borrows the key and emits `*m.get_mut(&k).unwrap() = v`; it changes an existing key and panics on a missing one.

`len` and `empty?` take a map through `sequence`.

The `map-at`, `assoc-at` and `set-at!` collection rules pick all of this from the inferred map type, so the prelude has one API for every map.

A key that lacks its map's key traits is the existing missing-trait error.

## Iterator functions

- `iter` yields `(ref a)` for a vector or a slice, and `(pair (ref key) (ref value))` for a map. `copied` yields copies, so its elements must be `copy`.
- `(count (iter coll))` emits `crate::rt::length(coll.len())`, because the collection already knows its length.

  `count` is a prelude macro that rewrites only that written form, so `count` on any other iterator, and on a vector that the compiler iterates for it, emits `crate::rt::count(...)`, which panics when the count does not fit in `int`.

  `count` as a value, as in `(let (counter count) ...)`, emits the path `crate::rt::count`.

- `filter` passes each element to its test as a reference, as Rust does, and so do `find`, `take-while` and `max-by-key`.

  Over `(iter years)` the test's parameter is `(ref (ref int))`, so `(filter (iter years) (fn (y) (> (deref y) 2020)))` emits `years.iter().filter(|y: &&i64| **y > 2020)`: the comparison copies the year out of the borrow that `deref` leaves, as [Adjustment](adjustment.md#adjustment) says.

- `(extend! items more)` takes an iterator and emits `items.extend(more)`.

  A vector passes as `more` by [Adjustment](adjustment.md#adjustment), so its items must be `copy`.

  For other items the source writes the clone, as `(extend! names (map more clone))`.

  A local gets a written type when its value ends in a Rust template, as `(vec)` does, and is a vector of shared borrows of a sized type.

  The type is written as in `let mut lent_years: Vec<&i64> = Vec::new();`, or as `Vec<&_>` when the items hold a function.

  The template may end a `do`, a `let` or a branch of the bound value.

  The type is written because Rust's `Vec` extends from items and from borrows of items, so rustc could not choose the items of an empty vector.

  The compiler does not read the template, so a template that builds a vector with items gets the type too.

- `(complement test)` is a macro that expands to `(fn (item) (not (test item)))`, so `(filter years (complement even?))` tests each item with no closure around `even?`. A `test` that is itself a call runs once per item. `(identity x)` emits `x`.
- `range` takes an `integer`, a prelude trait of the integer types.
- An `iterator` is an error, `L0458`, anywhere in a struct field or an enum payload, and inside a function type in a top-level function's parameter or result or in a trait method's signature, because Rust names an iterator's type only as the type of a function's own parameter or result.

  `(defstruct feed :items (iterator int))` would emit `items: _`, `(defstruct tally :counter (fn ((iterator (ref int))) int))` would emit `counter: fn(_) -> i64`, and passing `count` to `(defn tally (counter years) (counter (iter years)))` would emit `counter: impl FnOnce(_) -> i64`.

  Store or pass the collection and call `iter` where the items are used instead.

  `L0458` does not stop the ownership checks, so a program whose only type errors are `L0458` also reports its ownership errors.

- A closure bound by `local`, directly or as a result of an `if`, a `match` or a `do`, whose parameter holds an `iterator` and whose body calls a method on that parameter is an error, `L0458`, because Rust must know a closure parameter's type before the closure calls a method on it.

  `(let (largest (fn (it) (max it))) ...)` would emit `|it: _| it.max()`.

  A closure that passes the parameter to a function, as `(fn (it) (sum-of it))` does, or returns it, leaves the type for rustc to infer.

- A function generic over `integer` can call `range`: the prelude's `step` trait states Rust's requirement `Range<N>: Iterator<Item = N>`, and the function's emitted signature carries it as a `where` predicate.
