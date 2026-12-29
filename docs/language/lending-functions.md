# Lending functions

A **lending function** is a named function that borrows a parameter and whose result can hold a borrow. The result is one of these:

- a borrow, or a value that holds one, as in `(defn label-of (badge) (:label badge))`
- a closure that captures a borrowed parameter, as in `(defn sizer (badge) (fn () (:size badge)))`
- a closure, when the function also takes a function
- an iterator, as in `(defn raised (numbers) (map (iter numbers) (fn (number) (+ number 1))))`

A function that returns a closure without such a capture is not a lending function: `(defn size-now (badge) (let (size (:size badge)) (fn () size)))`. The compiler stores it in a closure that takes the parameter by value: `Some(|argument: Badge| size_now(&argument))`.

## Where the function keeps its signature

An enum payload, a branch or a block stores two kinds of function under their own signature, with no closure around them:

- a lending function, because the closure would own the parameter that the result borrows
- a function that changes a Copy parameter for its caller, because the closure would change a copy

rustc reports these cases of a function that is stored under its own signature:

- a call that passes the parameter by value, as in `((unwrap (some label-of)) badge)`
- a place whose type the compiler writes, such as a loop binding, a `def`, a parameter or the result of a `defn`, or an argument of a positional constructor: `(defn give () label-of)` fails, and so does `(defn give () raised!)` with `(defn raised! (n) (set! n (+ n 1)) n)`
- a function that borrows a parameter, takes a function and returns a closure, when nothing calls the stored value, because no call says which function it takes

## Where a closure takes its place

A `let`, an argument or a `vec` of only bare names puts a lending function in a closure that owns the parameter. `knave` refuses it with `L0510` or `L0520`, except in a `def`, where rustc reports it. If the function returns an iterator that its type does not show to hold a borrow, as in `(let (reader raised) ...)`, rustc reports it.

rustc also reports a `let` of a generic function that borrows a parameter, when a call passes it a function and the result can hold that function: `(let (note noted) (note seven badge))` with `(defn noted (value badge) (println (:label badge)) value)`, when other calls make `value` generic.

A `let`, an argument or a field refuses with `L0507` a named function whose signature names a lifetime, such as `(type left-of (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))`. A branch and an enum payload take such a function.

## Text parameters

A function that returns a borrow of a text parameter with no written type, such as `(defn cut (s) (trim s))`, goes without such a closure into a place that keeps it: `(vec cut)` emits `vec![cut]`. These places keep a function:

- an element of a `vec` or a map, a field, an argument of a positional constructor and an enum payload
- a parameter of a `defn` that only calls it, drops it or passes it to such a parameter
- a `let` whose function goes only to calls and to the places of this list

As any other argument, and in any other `let`, `knave` refuses the function with `L0510`, as in `(keep cut)` with `(defn keep (action) (some action))`, because the emitted `keep` gives the text one lifetime for all calls of `action`.

If the argument takes the function from a branch or a `def`, as in `(keep (if c cut cut))`, rustc reports it in place of `knave`.
