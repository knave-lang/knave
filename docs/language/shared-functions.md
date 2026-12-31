# Shared functions

In Rust, each named function and each closure has a type of its own. A `fn` type fits every function that has the same parameters and result and captures nothing.

The examples use `(defn seven () 7)`, `(defn eight () 8)` and `(defstruct (shelf a) :item a :size int)`.

## Two functions in one `let`

### Where the type goes

If `set!`, `push!` or `assoc` puts a second function into a `let`, the emitted `let` names the `fn` type once: `(let (h (vec)) (push! h seven) (push! h eight) ...)` emits `let mut h: Vec<fn() -> i64> = Vec::new();`.

The rule counts the functions of one place. A place is one of these:

- the `let` itself
- the elements of its `vec`
- the values of its map
- one type parameter of its enum or `pair`

The rule covers a function that the source writes directly:

- the name of a `defn` or of a positional constructor
- a closure that captures nothing

A directly written function stands at the place itself or inside `some`, `vec`, `pair`, `box`, a map or an enum payload there. It can also be the value of an `if` or a `match` there, or the last expression of a `do` or a `let`.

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

### Where no type goes

A `let` that only one function reaches gets no type.

A read of the place counts as no function. A read is one of these:

- a `get`
- a test such as `none?`
- a call of a function that borrows the place and does not change it
- a Rust template that takes no other function

A `let` with a written type keeps that type.

A place that starts with two functions side by side in one `vec` gets no type, because rustc gives such a `vec` the `fn` type: `(let (h (vec seven eight)) (push! h nine) ...)` emits `let mut h = vec![seven, eight];`.

If a function that is not written directly reaches the `let`, the `let` gets no type, because the compiler cannot tell that a `fn` type fits. A function that enters through a part of the `let`, such as `(second h)`, does not count here.

## Two functions beside each other

If one expression puts two different functions into one place and nothing gives the place its `fn` type, the first function takes a cast: `(vec (some seven) (some eight))` emits `vec![Some(seven as fn() -> i64), Some(eight)]`. rustc takes the type of the place from that function.

The place can be in each of these, also when a `defn` returns the expression or a call takes it, as `len` does here:

- a `vec`, a `hash-map` or a `sorted-map`
- the payloads of one enum constructor, in the order that the source writes them. A constructor without labels counts its closures last, and an operator such as `+` is a closure in the emitted Rust
- the branches of an `if` or a `match`

The emitted Rust writes the `fn` type again where rustc does not carry it over:

- **Each branch** of an `if` or a `match` takes a cast: `(if c (some seven) (some eight))` emits `if c { Some(seven as fn() -> i64) } else { Some(eight as fn() -> i64) }`.
- **Each map** takes a cast in its first item, as in `(vec (hash-map "a" seven) (hash-map "a" eight))`, except in [the places that the rule does not cover](#what-the-two-rules-do-not-cover).
- **Each payload** of a constructor without labels takes a cast, if the functions stand inside a `some` or another value and rustc already knows that value but not its function.

rustc knows a value without its function in these places:

- in the result of a `defn`, if the emitted result says `impl Fn`, as in `(defn packed-pair () (crate/packed (some seven) (some eight)))`
- after an element without a function, as in `(vec (crate/packed none none) (crate/packed (some seven) (some eight)))`
- in a payload or a parameter whose declared type writes that value, such as `(option a)`

In these places, the first branch of an `if` or a `match` takes the cast alone.

A map also takes the cast for one function in each of these places, because the `fn` type of the place does not reach the inserts:

- the value of a `let`, a `local` or a `the` with a written type, as in `(let ((h (hash-map int (fn () int))) (hash-map 1 seven)) ...)`
- the first value of a `let` whose emitted type names `fn`
- an argument of a `defn` or of a trait method that the program calls by its name
- a field that a positional constructor fills, as in `(->shelf (hash-map 1 seven) 1)`
- an enum payload whose declared type holds the map, as in `(e/held (hash-map 1 seven))` with `(defenum e (held (hash-map int (fn () int))))`
- the result of a `defn` or of a closure, if [the emitted signature names the `fn` type](#where-the-emitted-signature-names-the-type)
- the result of a closure in a `let` with a written type, as in `(let ((f (fn () (hash-map int (fn () int)))) (fn () (hash-map 1 seven))) ...)`

[The rule does not cover](#what-the-two-rules-do-not-cover) one function in a map in any other place with a `fn` type.

No cast goes where rustc joins the functions without one, as in `(vec seven eight)` and `(if c seven eight)`. An `if` that ends a `defn` with a `recur` is the exception: rustc does not join its functions, and [the rule does not cover them](#what-the-two-rules-do-not-cover). Apart from the map above, no cast goes where only one function reaches the place.

No cast goes where the declared type of a payload names the `fn` type, as in `(rota/slots (vec (some seven) (some eight)))` with `(defenum rota (slots (vec (option (fn () int)))))`. The same holds for a parameter that names the type.

If one element of a `vec` is an `if`, a `match` or a `do`, rustc needs the cast on the first element: `(vec nine (if c seven eight))` emits `vec![nine as fn() -> i64, if c { seven } else { eight }]`.

If the result of the function holds a borrow, the cast writes `_` for the result, as the type on a `let` does.

### Where the emitted signature names the type

No cast goes in the result of a `defn` where the emitted signature names the `fn` type, except in a map. The signature names the type in these places:

- in the result of a `defn` with a borrowed parameter, written or inferred. `(defn slots ((s (ref str))) (vec (some seven) (some eight)))` emits `fn slots(s: &str) -> Vec<Option<fn() -> i64>>`. A result that is itself a function says `impl Fn`.
- in the result of a closure that a `defn` or a trait method returns. `(defn slots () (fn () (vec (some seven) (some eight))))` emits `fn slots() -> impl Fn() -> Vec<Option<fn() -> i64>>`. The closure can also be a side of a `pair` or the end of a `loop`.

In the result of any other `defn`, the signature says `impl Fn`, and the casts stay.

If the `defn` has no borrowed parameter, the casts also stay in a returned closure that stands in another value, such as a `some` or a `vec`. They stay in every `defn` if a `let` holds the closure first, or if a branch of an `if` gives it, because rustc then checks the closure without the signature.

### Arguments that the emitted Rust borrows or binds

If the parameter is a `(ref (vec a))` or a slice, rustc knows the type only in a `vec` that is the argument itself: `(size (vec (some seven) (some eight)))` takes no cast, and `(size (if c (vec (some seven)) (vec (some eight))))` takes one in each branch.

If a `let` keeps a borrow that the call gives back, the emitted Rust puts the `vec` in a `let` of its own, where the first function takes the cast: `(let (slot (front (vec (some seven) (some eight)))) ...)` emits `let owner = vec![Some(seven as fn() -> i64), Some(eight)];`.

The same holds for an argument that the emitted Rust puts in a `let`, because a template repeats it or because it reads what a `mut` argument lends.

## What the two rules do not cover

This section holds for two functions in one `let` and for two functions beside each other.

rustc reports a second function in each of these cases, unless another part of the program gives the place its `fn` type:

- **A closure that captures**, because it has no `fn` type.
- **A `hash-map` or a `sorted-map` that starts with one function**, as in `(let (h (hash-map "a" seven)) (set! h (assoc h "b" eight)) ...)`, because the `let` gets no type. If the `let` shows its type for another reason, as with the number key of `(hash-map 1 seven)`, the first function takes a cast and the program compiles.
- **A map in a place whose `fn` type does not reach it.** The map holds one function, or it is one of several such maps in a `vec` or in the branches of an `if` or a `match`. A `the` around the map or the `vec` gives it the type, as in `(def reg (the (hash-map int (fn () int)) (hash-map 1 seven)))`. The places are these:
  - what `set!`, `push!`, `insert-at!`, `assoc`, `assoc-in` or `update` puts into a `let`, a field or an element, as in `(set! h (some (hash-map "a" eight)))` or `(assoc x :m (hash-map 1 eight))`
  - the value of a `def`, as in `(def reg (hash-map 1 seven))` or `(def reg (vec (hash-map 1 seven) (hash-map 1 eight)))`
  - the result of a trait method, as in `(impl acts dog (acts (d) (hash-map 1 seven)))`
  - a field that a constructor with labels fills, as in `(->reg :m (hash-map 1 seven))`, and the default of a field
  - an argument of a `fn`, or of a function that a local, a parameter or a field holds, as in `(let (f (fn (m) (len m))) (f (hash-map 1 seven)))`
  - the result of a `fn` that is an argument or fills a field, as in `(call (fn () (hash-map 1 seven)))`
  - the result of a closure that a `defn` gives back from a `let`, from a branch of an `if` or inside another value, as in `(defn made () (some (fn () (hash-map 1 seven))))`
  - the first value of a `loop` binder, as in `(loop (m (hash-map 1 seven) n 0) ...)`, and a value that `recur` passes
- **A function that goes through a call.** The call is of a `defn`, a Rust template, a method such as `unwrap-or`, or a `fn` that the source writes in place. The call and its arguments keep the Rust that they have without this rule in each of these cases:
  - two arguments share a type parameter, as in `(unwrap-or (some nine) seven)`
  - a closure argument returns the function, as in `(reduce (range 0 2) nine (fn (held turn) seven))` or `(let ((x (option (fn () int))) (unwrap-or-else none (fn () (some eight)))) ...)`
  - a `reduce` gives back what its closure receives, as in `(vec (some nine) (reduce (range 0 2) none (fn (held turn) (if (> turn 0) (some seven) held))))`, also with a `vec` in place of the option
  - the call stands beside another function, as in `(vec (some seven) (identity (some eight)))`. Two functions inside the argument still follow the rule, as in `(vec (identity (crate/packed seven eight)))`
  - the call gives an argument back as the result of a `defn` or into a place with a written type, as in `(defn chosen-slot (c) (unwrap (some (if c (some seven) (some eight)))))`
  - the call gives an argument or a part of it back into an enum payload, a side of a `pair` or a field, as in `(some (identity (vec (some seven) (some eight))))`
- **A function in a `let` that ends in its own name, beside another function**, as in `(vec (some nine) (let (a (some seven)) a))`. The same holds if that `let` holds no function, as in `(vec (ok nine) (let (v (err 3)) v))`, and for one function in two maps, as in `(vec (let (m (hash-map 1 nine)) m) (hash-map 1 nine))`.
- **Two functions that a `loop` gives back**, as in `(loop (n 0) (if (> n 1) (some seven) (if (= n 7) (some eight) (recur (+ n 1)))))`.
- **Two functions that a `defn` with a `recur` gives back**, as in `(defn chosen (n) (if (= n 0) seven (if (= n 1) eight (recur (- n 1)))))`, also from a `cond` or with two closures, because the emitted Rust returns each function on its own. Inside a `some` or another value, as in `(some seven)` and `(some eight)`, the rule covers them.
- **Two functions behind a `ref`**, as in `(vec (ref seven) (ref eight))`, because a cast on the first one does not reach the second.
- **A function that is not written directly, beside or after one that is**, as in `(push! h (some seven))` and then `(push! h (some chosen))`, or in `(vec (some seven) (some chosen))`. Such a function comes out of a `the`, a `def`, another local or a parameter.
- **A function in a struct**, as in `(push! h (->shelf seven 1))` and `(push! h (->shelf eight 1))`, or in a field that `set!` replaces.
- **A function that enters through a part of the `let`**, as in `(set! (first h) (some seven))` or `(push! (second h) seven)`.
- **A function that `insert-at!`, a `defn` or a mutable borrow puts into the place.**
- **A function that takes a borrow where the program uses it.** The source can declare the borrow, as in `(defn width ((text (ref str))) (len text))`. The compiler can also infer it, as in `(let (f size-of) (println (f "ada")) (set! f size-more) ...)` with `(defn size-of (s) (len s))` and `(defn size-more (s) (+ 1 (len s)))`.
- **A named function whose parameter the emitted Rust borrows, inside a holder**, as in `(some big?)` with `(defn big? (badge) (> (:size badge) 3))`. Outside a holder, as in `(let (h big?) ... (set! h small?) ...)`, the rule covers such a function.
- **A function that takes or returns a function.**
- **A second function in a `vec` that a call borrows**, as in `(both (vec (some seven)) (vec (some eight)))` with two `(ref (vec a))` parameters, because the emitted parameter is a slice.
- **One function in a `vec` that a call borrows, if the argument is not the `vec` itself**, as in `(size (if c (vec (some seven)) (vec)))` with a `(ref (vec (option (fn () int))))` parameter, because rustc does not carry the type of a slice into the branch. The same holds for a map in such a `vec`. A `the` around the argument gives it the type.
- **A function in an argument whose borrow a `let` of the source or of the emitted Rust keeps**, as in `(let (slot (front (vec (some seven)))) ...)` or `(let (slot (front (some (vec (some seven) (some eight))))) ...)`, because the emitted `let` of the argument has no type. A `vec` of several functions and a map follow the rule if they are the argument itself.
- **A second function that `recur` passes in another value beside a second new value**, as in `(recur (some eight) (+ n 1))` in a `loop` or a `defn` that starts with `(some seven)`, because the emitted Rust assigns both as one tuple.
- **A second function that `recur` passes to a `defn` by itself**, as in `(recur eight)` after `(go seven)`, because the emitted parameter is an `impl Fn`.
- **A function read from a field or an element**, beside a second function in a `vec`, a `hash-map` or a positional constructor, as in `(let (x (->shelf seven 1)) (vec (:item x) eight))`.
- **An `assoc` on the call of a constructor**, as in `(assoc (->shelf seven 1) :item eight)`.
