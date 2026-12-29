# Loans beneath a reference

A borrow into an argument also keeps every loan that the borrowed value holds, because Rust lets no reference outlive what its referent holds: `(ref (second (at ps 0)))` keeps lending both halves of the pair, and `(second (at ps 0))`, which copies a `(ref str)` out, lends only the second.

The same holds for each of these borrows:

- a borrow that a value keeps in a field declared as a reference
- a borrow held by a local whose type the emitted Rust writes, as it does for a type that holds an `int`
- a borrow held by a binder of a `loop` or by a parameter of a function called where it is written
- a borrow inside a value that a call takes or returns: with `(local g (vec (ref p)))`, a pattern on `(at g 0)` keeps lending both halves of `p`, and `(second (at g 0))` lends only the second

A template that only arranges its arguments, as the one of `pair` does, is not such a call. `try` is one, because Rust's `?` calls a function.

A borrow into a dereferenced value borrows through the reference, so it keeps what the reference lends: `(ref (second (deref (at v 0))))` keeps lending `v` and both halves of the item, and `(second (deref (at v 0)))` lends only the second.

A call that takes one reference and is passed a reference to a reference reads through the outer one, so with `(local q (ref p))`, `(clone (ref q))` lends the two halves of `p` apart, as `(clone q)` does.

A place that takes a reference and is given a reference to a reference also reads through the outer one. With `(local k (:inner (->boxed :inner (ref p))))`, `(local (q (ref (pair (ref str) (ref str)))) k)` holds the loans of `p` one reference higher than `k` does.
