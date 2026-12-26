# Growing types

## Types that grow without end

A generic function or `impl` compiles once for each type a program uses it with.

An `impl` body that uses its own trait on a larger type each time, directly or through a function, would need infinitely many types, so it is `L0473` at the call whose type grows, as `(str (->tag (:value t)))` is in the `display` of `(tag a)`: the field read lends the field, so `(tag int)` needs `(tag (ref int))`, which needs `(tag (ref (ref int)))`.

`(str (->tag (clone (:value t))))` keeps the type.

The compiler follows the types from `main`, so a definition that `main` does not reach reports nothing.

The compiler stops following the types when a function is nested in itself through more than 128 types, or when a nested function's types hold more than 65,536 parts.

A function without type parameters compiles once, so the count starts again after one.

Both limits only bound the search.

The compiler reports `L0473` there only if three rounds in a row make the same calls, no type argument loses a part from one round to the next, and the types grow.

Otherwise it reports nothing, so a chain of ever larger types that ends compiles.

The compiler compares the types that the emitted Rust passes, so a borrow that Rust receives once counts once: `(again (ref (at (:cells r) 0)))` keeps its type when `again` takes a borrow of its argument.

The compiler reports the growth that it can show.

It counts a call only when it can show that Rust compiles the call.

An endless program whose growth it cannot follow still reaches Rust, which refuses it as `L0604`.

For example, the compiler does not follow the growth in these programs:

- The growth starts after the same code ran at a much larger type, or the compiler stops at a limit before it reaches the growth.
- The type grows in a value that `main` returns as its error.
- The type grows through a bound of a `rust` template that the program writes, itself or through a macro, because a bound does not say that the template calls a method. An example is `(width-of (->tag (:value t)))`, where `width-of` is `(rust "(std::mem::size_of_val({0}) as i64)" (where ((a display)) (fn ((ref a)) int)))`.
- The type grows in the argument of such a template, or in code that runs after one, because the template can drop its argument or return. Examples are `(one (str (->tag (:value t))))`, where `one` is `(rust "1i64" (where (a) (fn (a) int)))`, and a call after `(leave)`, where `leave` is `(rust "return 1" (fn () int))`.
- The type grows in a function that the compiler does not see called, because Rust compiles only a function that is called.

  A function counts as called at the head of a call, in a local that is called, as an argument of a function that calls that parameter, and as an argument of a prelude function that calls it.

  Examples that do not count are `f` in `(vec f)`, in `(some f)`, in a call of a trait method that takes `f`, and in a `map` whose result nothing reads.

- The type grows in a `match` arm that no value can reach, which is the warning `L0803`. Rust drops most such arms before it compiles the calls in them, but it compiles some, such as the arm `_` after the arms `(some n)` and `none`.
- The type grows in code that runs after a call whose result type has no values, such as a type over Rust's `Infallible`, or after a loop that never ends.
- The type grows by a borrow in the result of a call through a function value, or by a borrow that such a call passes, because the call does not say which function runs. A function value is a function that is passed by name, held in a local or a field, returned, or chosen by an `if`. Examples are `(->tag (apply-to same (:value t)))` and `(let (f again) (f (ref x) 1))`.
- The type grows by a borrow that is added to a container that starts empty, as in `(let (c (vec)) (push! c (ref x)) (again (at c 0)))`.
- The type grows by the borrow of a field that is written as an item of a vector literal of several items, as in `(again (at (vec (:value t) (:value t)) 1))`.
- The type grows by a borrow in the result of a template that calls a method on a written `ref`, as in `(->tag (clone (ref (same (:value t)))))`.
- The type grows by a borrow in the result of a `rust` template that the program writes, itself or through a macro, because the template does not say whether its Rust keeps the borrow. An example is `(->tag (keep (same (:value t))))`, where `keep` is `(rust "{0}.clone()" (where ((a clone)) (fn (a) a)))` and nothing else in the `impl` clones an `a`.

Rust also stops at 128 nested types, and its count does not start again at a function without type parameters, so a chain that ends can still be too long for Rust, which is `L0604`.
