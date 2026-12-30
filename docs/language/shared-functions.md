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

A directly written function stands at the place itself or inside `some`, `vec`, `pair`, `box`, a map or an enum payload there. It can also be the value of an `if`, a `match`, a `do` or a `let` there, or an argument such as the second one of `unwrap-or`.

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

## Two functions beside each other

If one expression puts two different functions into one place and nothing gives the place its `fn` type, the first function takes a cast: `(vec (some seven) (some eight))` emits `vec![Some(seven as fn() -> i64), Some(eight)]`. rustc takes the type of the place from that function.

The place can be in each of these, also when a `defn` returns the expression:

- a `vec`, a `hash-map` or a `sorted-map`
- the payloads of one enum constructor, in the order that the source writes them
- the arguments of a call that share a type parameter, as in `(unwrap-or (some nine) seven)`, and the result of a closure argument, as in `(reduce (range 0 2) nine (fn (held turn) seven))`
- the branches of an `if` or a `match`

The emitted Rust writes the `fn` type again where rustc does not carry it over:

- **Each branch** of an `if` or a `match` takes a cast: `(if c (some seven) (some eight))` emits `if c { Some(seven as fn() -> i64) } else { Some(eight as fn() -> i64) }`. If the `if` or the `match` is the result of a `defn` or follows an element without a function, the first branch alone takes it.
- **A `let` that ends in its own name** takes a cast in its value, as in `(vec (some nine) (let (a (some seven)) a))`.
- **Each map** takes a cast in its first item, as in `(vec (hash-map "a" seven) (hash-map "a" eight))`.
- **The first closure argument** of a call takes a cast in its body, if no receiver or earlier argument gives the place its type, as in `(vec (some seven) (unwrap-or-else none (fn () (some eight))))`.
- **Each argument** of a call or of a constructor without labels takes a cast, if the functions stand inside a `some` or another value and rustc already knows that value but not its function.

rustc knows a value without its function in two places:

- in the result of a `defn`, as in `(defn both () (crate/packed (some seven) (some eight)))`
- after an element without a function, as in `(vec (crate/packed none none) (crate/packed (some seven) (some eight)))`

A `let`, a map or a closure argument also takes this cast for one function, if the place has a written `fn` type that does not reach the function. `(let ((x (option (fn () int))) (unwrap-or-else none (fn () (some eight)))) ...)` emits `None.unwrap_or_else(|| Some(eight as fn() -> i64))`.

The first element and the first closure both take a cast in `(vec seven (made (fn () eight) (fn () 2)))` with `(type made (where (a) (fn ((fn () a) a) a)))`.

No cast goes where rustc joins the functions without one, as in `(vec seven eight)`, `(let (v (vec seven eight)) v)` and `(if c seven eight)`. Apart from the case above, no cast goes where only one function reaches the place.

If one element of a `vec` is an `if`, a `do` or a call, rustc needs the cast on the first element: `(vec nine (if c seven eight))` emits `vec![nine as fn() -> i64, if c { seven } else { eight }]`.

If the result of the function holds a borrow, the cast writes `_` for the result, as the type on a `let` does.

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
- **One function in a map or in a call such as `unwrap-or`, if `set!` or `push!` puts the value into a typed place**, as in `(set! h (some (hash-map "a" eight)))` or `(set! h (unwrap-or (some (some nine)) none))`, because the type of the place does not reach the function.
- **A function that is not written directly, beside or after one that is**, as in `(push! h (some seven))` and then `(push! h (some chosen))`, or in `(vec (some seven) (some chosen))`. Such a function comes out of a `the`, a `def`, another local, a parameter or the call of a `defn`.
- **A function in a struct**, as in `(push! h (->shelf seven 1))` and `(push! h (->shelf eight 1))`, or in a field that `set!` replaces.
- **A function that enters through a part of the `let`**, as in `(set! (first h) (some seven))` or `(push! (second h) seven)`.
- **A function that `insert-at!`, a `defn` or a mutable borrow puts into the place.**
- **A function that takes a borrow where the program uses it.** The source can declare the borrow, as in `(defn width ((text (ref str))) (len text))`. The compiler can also infer it, as in `(let (f size-of) (println (f "ada")) (set! f size-more) ...)` with `(defn size-of (s) (len s))` and `(defn size-more (s) (+ 1 (len s)))`.
- **A named function whose parameter the emitted Rust borrows, inside a holder**, as in `(some big?)` with `(defn big? (badge) (> (:size badge) 3))`. Outside a holder, as in `(let (h big?) ... (set! h small?) ...)`, the rule covers such a function.
- **A function that takes or returns a function.**
- **A second function in a `vec` that a call borrows**, as in `(both (vec (some seven)) (vec (some eight)))` with two `(ref (vec a))` parameters, because the emitted parameter is a slice.
- **A second function that `recur` passes to a `loop`**, as in `(recur (some eight))` in a `loop` that starts with `(some seven)`.
- **A `reduce` that starts with a function and gives back what its closure receives**, as in `(reduce (range 0 2) seven (fn (held turn) held))`.
- **A function read from a field or an element**, beside a second function in a `vec`, a `hash-map` or a positional constructor, as in `(let (x (->shelf seven 1)) (vec (:item x) eight))`.
- **Two functions that a call gives to a struct field or to a parameter whose whole type is a function**, as in `(->shelf (either seven eight) 1)` or `(run-it (either seven eight))`, with `(type either (where (a) (fn (a a) a)))` and `(defn run-it ((action (fn () int))) (action))`.
- **One function in a map, if a `let` that ends in its own name holds the map or stands beside it**, as in `(let (m (hash-map 1 nine)) m)`, also inside a `box`, and in `(vec (let (m (hash-map)) m) (hash-map 1 nine))`.
- **An `assoc` on the call of a constructor**, as in `(assoc (->shelf seven 1) :item eight)`.
