# Shared functions

In Rust, each named function and each closure has a type of its own. A `fn` type fits every function that has the same parameters and result and captures nothing.

The examples use `(defn seven () 7)`, `(defn eight () 8)` and `(defstruct (shelf a) :item a :size int)`.

## Where the type goes

If `set!`, `push!` or `assoc` puts a second function into a `let`, the emitted `let` names the `fn` type once: `(let (h (vec)) (push! h seven) (push! h eight) ...)` emits `let mut h: Vec<fn() -> i64> = Vec::new();`.

The rule counts the functions of one place. A place is one of these:

- the `let` itself
- the elements of its `vec`
- the values of its map
- one type parameter of its enum or `pair`

The rule covers a function that the source writes directly:

- the name of a `defn` or of a positional constructor
- a closure that captures nothing

A directly written function stands at the place itself or inside `some`, `vec`, `pair` or an enum payload there.

An `assoc` on a `let` counts for that `let`, also when another `let` binds the result: `(let (h (vec seven) k (assoc h 0 eight)) ...)` puts the type on `h`.

The type names `fn` only at a place that two or more different functions reach. At every other place that holds a function, the type writes `_` and rustc infers it. The second `vec` of this `let` takes a closure that captures:

```text
(let (h (pair (vec) (vec)))
  (push! (second h) (fn () step))
  (set! h (pair (vec seven) (vec)))
  (set! h (pair (vec eight) (vec)))
  ...)
```

The emitted `let` is `let mut h: (Vec<fn() -> i64>, Vec<_>) = (Vec::new(), Vec::new());`.

If the `let` shows its type for another reason, the places that this rule does not reach keep what that type writes. A `let` that holds an `int` or a `u8` beside its functions shows its type, as in `let mut h: ((Vec<fn() -> i64>, Vec<fn() -> i64>), u8)`.

If the result of the function holds a borrow, the type writes `_` for the result and rustc infers it: `let mut name: fn() -> _ = first_name;`.

## Where no type goes

A `let` that only one function reaches gets no type.

A read of the place counts as no function. A read is one of these:

- a `get`
- a test such as `none?`
- a call of a function that borrows the place and does not change it
- a Rust template that takes no other function

A `let` with a written type keeps that type.

A place that starts with two functions side by side in one `vec` gets no type, because rustc gives such a `vec` the `fn` type: `(let (h (vec seven eight)) (push! h nine) ...)` emits `let mut h = vec![seven, eight];`.

If a function that is not written directly reaches the `let`, the `let` gets no type, because the compiler cannot tell that a `fn` type fits. A function that enters through a part of the `let`, such as `(second h)`, does not count here.

## What the rule does not cover

rustc reports a second function in each of these cases, unless another part of the program gives the place its `fn` type:

- **A closure that captures**, because it has no `fn` type.
- **A `hash-map` or a `sorted-map` that starts with items**, as in `(let (h (hash-map "a" seven)) (set! h (assoc h "b" eight)) ...)`, because the type on the `let` does not reach the inserts.
- **Two functions in the value that starts the `let`**, as in `(vec (some seven) (some eight))` or `(row/two seven eight)`, when no later function reaches the place.
- **A function that is not written directly, after one that is**, as in `(push! h (some seven))` and then `(push! h (some (if c seven eight)))`. Such a function comes out of an `if`, a `match`, a `do`, a `the`, a call such as `box`, a `def` or another local.
- **A function in a struct**, as in `(push! h (->shelf seven 1))` and `(push! h (->shelf eight 1))`, or in a field that `set!` replaces.
- **A function that enters through a part of the `let`**, as in `(set! (first h) (some seven))` or `(push! (second h) seven)`.
- **A function that `insert-at!`, a `defn` or a mutable borrow puts into the place.**
- **A function that takes a borrow where the program uses it.** The source can declare the borrow, as in `(defn width ((text (ref str))) (len text))`. The compiler can also infer it, as in `(let (f size-of) (println (f "ada")) (set! f size-more) ...)` with `(defn size-of (s) (len s))` and `(defn size-more (s) (+ 1 (len s)))`.
- **A named function whose parameter the emitted Rust borrows, inside a holder**, as in `(some big?)` with `(defn big? (badge) (> (:size badge) 3))`. Outside a holder, as in `(let (h big?) ... (set! h small?) ...)`, the rule covers such a function.
- **A function that takes or returns a function.**
- **A function read from a field or an element**, beside a second function in a `vec`, a `hash-map` or a positional constructor, as in `(let (x (->shelf seven 1)) (vec (:item x) eight))`.
- **An `assoc` on the call of a constructor**, as in `(assoc (->shelf seven 1) :item eight)`.
