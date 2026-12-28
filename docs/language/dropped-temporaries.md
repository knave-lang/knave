# Temporaries of an argument that a closure result keeps

## What the result keeps

An argument that is a reference to the borrow that the result keeps is copied through that reference, so only what lies beneath it is checked. The parameter keeps the references of its emitted Rust type, so a parameter without a written type that takes text keeps one, whether its caller's text has a written type or not.

With `(defn hello (name) (fn () (println (str "hi " name))))`, `(hello (at (ref (vec (as-str y))) 0))` keeps only the borrow of `y`, and not the `vec`.

The references are those of the emitted Rust, where a field of a generic struct is read as it is stored. `(:inner (->boxed :inner (as-str y)))` is one reference to text, so `(hello (unwrap (first (ref (vec (:inner (->boxed :inner (as-str y))))))))` keeps the reference into the `vec` and is an `L0520`.

A `deref` of such a field copies the value out from behind the stored reference. `(let (v (deref (:inner (->boxed :inner (ref (pair (as-str y) 1)))))) (first v))` keeps only the borrow of `y`. A `ref` of that `deref` is the stored reference itself.

A result that keeps the reference itself is an `L0520`, as when another call passes `hello` an `int`, which makes `hello` generic, or with `(defn greeter (name) (fn () name))`.

## What the argument drops before the call

A temporary that a template drops before it returns, such as `(ref (some (as-str y)))` in `(hash-map 1 (ref (some (as-str y))))`, is an `L0520` even when the result keeps only what lies beneath it, if the type of the result holds no borrow, as the closure of `hello`.

If that type holds a borrow, or a `let` in the argument binds the template's value, a local owns the temporary for longer, and only a kept temporary is reported.

A block of the argument, as a `let`, the body of a `loop`, a branch of an `if` or a `match` arm, drops its locals and its temporaries when it ends. A reference to one of them that leaves the block is an `L0520`, whatever the result keeps, only when the emitted value still is that reference, as `(ref v)` in `(hello (at (let (v (vec (as-str y))) (ref v)) 0))`.

A block that gives the value beneath the reference copies it, so the temporary is not reported. The block reads the value out, as `(let (v (ref (pair 1 2))) (second v))`, or the parameter takes one reference less than the block's forms give, as in `(hello (if c (ref (as-str y)) (ref "a")))`.

The value of a `let` in the argument, and the head of a `let-match`, drop their temporaries when they are bound, except those that Rust or an `owner` keeps for the local. A local that still holds a reference to a dropped one is an `L0520`.

A `ref` of a field of a block's local, as `(ref (first v))`, is a reference to that local, unless the field is read through a stored reference.

An item read out of a temporary is copied whether or not the temporary holds an item of another one, so `(hello (unwrap (deref (ref (some (:inner (->boxed :inner (as-str y))))))))` keeps only the borrow of `y`.

A temporary in the head of a `match` that has several arms outlives the arms, so only a kept one is reported.

A `loop` that is left with one constant only, as `(loop (i 0) (if (= i 1) "l" (recur (+ i 1))))`, is a constant and not a temporary. A `loop` with two exits is a temporary.

A `clone` that takes a reference to a reference to a struct, an enum or a collection, as `(clone (ref (ref (hash-map 1 (as-str y)))))`, gives an owned value. That value is a temporary of its own and ends with the statement or the block that holds it, so an item that a `get` borrows from it is an `L0520`.

A name that a pattern binds through a reference points into the matched value. It is an `L0520` when it leaves the block that drops that value inside a built value, as in `(some (let-match ((pair a _) (ref (pair (as-str y) 1))) a))`, or when the pattern matches a `deref` of a reference that a block lends. It is not checked when the matched value holds text from a parameter without a written type.
