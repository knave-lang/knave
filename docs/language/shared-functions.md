# Shared functions

In Rust, each named function and each closure has a type of its own.

A place is a `let`, a vector or map element, a field, an enum payload, a branch or a loop binding.

If a second function without captures reaches the place of a first function, the compiler writes the `fn` type once, so that both fit. The second function reaches the place through `set!`, `push!`, a sibling element, field or argument, a branch or a loop.

The examples use `(defn seven () 7)`, `(defn eight () 8)` and `(defn nine () 9)`.

## Where the type goes

The type goes on the `let` when that is enough: `(let (action nine) (set! action seven) ...)` emits `let mut action: fn() -> i64 = nine;`.

If no `let` type reaches the place, the first function there takes a cast: `(vec (some nine) (some eight) none)` emits `vec![Some(nine as fn() -> i64), Some(eight), None]`.

No `let` type reaches any of these:

- an element of a `vec` that no `let` binds
- a branch
- the receiver of a method
- an insert of a `hash-map`
- an argument of a function whose result depends on the type of the argument

The type goes where the function first enters a place, and not where the function is read:

- `(some (unwrap (some (fn () 4))))` beside a second function emits `Some(Some((|| 4) as fn() -> i64).unwrap())`.
- A function that is read from a `let` takes its type on that `let`.

If a local is called with a named function, and the function in the local then shares a place with another function, the local takes its type on its `let`. Without that type, the call fixes the Rust type of the local to that one argument.

Each branch takes its own cast.

A loop with two or more bindings casts the function that `recur` passes, because Rust's destructuring assignment does not coerce: `(loop (held (some nine) turns 0) ... (recur (some seven) (+ turns 1)))` emits `(held, turns) = (Some(seven as fn() -> i64), turns + 1)`.

If the parameters of the type hold no borrow, each borrow of its result is `'static`: with `(defn first-name () "first")`, the type is `fn() -> &'static str`.

## Where no type goes

A `let`, a vector or an argument that a `fn` pointer enters first, such as the value of a `def`, gets no type: `(let (action chosen) (set! action seven) ...)` with `(def chosen (if c seven eight))` emits `let mut action = *CHOSEN;`.

A place that only one function reaches gets no type, unless the function takes a function and no call says which, as in `(vec run-it)` with `(defn run-it ((action (fn () int))) (action))`.

A `vec` of only bare names and closures gets no type, because rustc finds their common type: `(vec nine seven)` emits `vec![nine, seven]`.

rustc checks a later element of another form, such as an `if`, against the type of the first element. The first element then takes a cast: `(vec nine (if c seven eight))` emits `vec![nine as fn() -> i64, if c { seven } else { eight }]`.

## What the rule does not cover

A closure that captures has no `fn` type, so rustc reports a second function beside it.

rustc also reports a second function in these shapes, with `(defstruct (shelf a) :item a :size int)`:

- a field read in a `vec`, as in `(let (x (->shelf seven 1)) (vec (:item x) eight))`, because the emitted `vec` borrows the field
- an `assoc` whose base is a constructor call, as in `(assoc (->shelf seven 1) :item eight)`, or a `let` of one, when every call of the constructor passes a function, because `make_shelf` then returns `Shelf<impl Fn() -> i64>`
- a second function beside the result of a `defn` that returns a function or a holder of one, as in `(let (slot (pick)) (set! slot (some eight)))` with `(defn pick () (some seven))`, because `pick` returns `Option<impl Fn() -> i64>`
- a `recur` that passes a named function to a function parameter of a `defn`, as in `(defn spin (action turns) (if (= turns 0) (action) (recur seven (- turns 1))))`, because the parameter is an `impl Fn`
- a function parameter that a `defn` adds to a `vec` parameter, as in `(defn add! (actions action) (push! actions action))`, when every call passes functions, because the parameter is an `impl Fn`

A **lending function** is a named function that borrows a parameter and returns a borrow, such as `(defn label-of (badge) (:label badge))`.

An enum payload, a branch or a block stores two kinds of function under their own signature, with no closure around them:

- a lending function, because the closure would own the parameter that the result borrows
- a function that changes a Copy parameter for its caller, because the closure would change a copy

rustc reports two uses of a function that is stored under its own signature:

- a call that passes the parameter by value, as in `((unwrap (some label-of)) badge)`
- a place whose type the compiler writes, such as a loop binding or a parameter of a `defn`

A `let`, an argument or a field refuses with `L0507` a named function whose signature names a lifetime, such as `(type left-of (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))`. A branch and an enum payload take such a function.
