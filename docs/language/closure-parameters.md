# Closure parameters

## How a function parameter is emitted

A function-typed parameter emits `impl Fn`, `impl FnMut` or `impl FnOnce`, and so does a returned closure behind its return type.

A function-typed parameter of a closure bound by `local` without a written type, or with a type written only by `the`, emits a borrowed trait object instead, unless the closure stores it or the body uses the binding other than by calling it, because a Rust closure's parameter cannot be `impl Fn`.

The trait object is `&dyn Fn` for an `Fn` parameter and `&mut dyn FnMut` otherwise, because Rust cannot call a borrowed `FnOnce`.

Each call of the binding borrows that argument, so `apply` in `(let (apply (fn (action) (action year))) ...)` called as `(apply (fn (n) (record n)))` emits `let apply = |action: &mut dyn FnMut(i64)| action(year);` and `apply(&mut |n: i64| record(n))`, and the binding accepts a different closure at each call.

When such a parameter's result holds a borrow and its parameters hold none, the result takes the enclosing function's shared lifetime, or `'static` when the function has none, because a Rust closure cannot declare a lifetime.

A `(let (show (fn (make) (make))) ...)` in `main` emits `|make: &mut dyn FnMut() -> Car<'static>|`, and the same closure in a function with the shared lifetime emits `Car<'a>`.

A call that passes a closure whose car borrows a local or an unshared parameter is `L0512`, at the closure.

When such a parameter takes a borrow, as `make` does in `(make (as-str name))`, its result can borrow from that argument alone, so a closure whose result borrows any local or parameter it captures is `L0512`.

A `defn` that calls its function parameter with a borrow of its own local follows the same rule.

The check follows each of these:

- A local, through the value that its `local` form gives it, whether the local is bound around the closure or inside it.
- A parameter of a closure literal, through the other arguments of the call that takes the literal.
- A call of a `local` closure or of a function parameter, through what that closure returns, wherever the value of the call goes, as in `(fn () (let (kept (called)) kept))`.

A struct update holds the borrows of its base only when a field that it leaves out can hold a borrow, so `(:make (assoc c :make "z"))` borrows nothing from `c`, and `(assoc c :year 2)` does.

A value read from a map by a key borrows the map.

Where Rust copies an inner borrow out of the closure's result, as `(unwrap (first makes))` does for a `(vec (ref str))` when the parameter returns `(ref str)`, only the inner borrow counts.

An `L0512` in one function hides none in another, even one that only a later round of the check can see.

The check does not report every closure whose result borrows too short.

It stays silent when it cannot tell what a borrow comes from, and rustc then reports the program.

The cases that follow are examples, not the full set.

The check stays silent for each of these:

- text that an iterator over `split` or `map` yields
- the result of a call that takes a function
- the result of a `defn` that returns a reference to a struct holding a borrow
- a borrow copied out of what a `defn` lends, as `(deref (elem v))` copies one with `(defn elem (v) (at v 0))` and `v` bound to `(vec "a")`
- a borrow inside a value that a call copies out of a reference argument, as `(mk r)` copies one with `(defn mk (c) (:make c))` and `r` bound to `(ref c)`, and as `(unwrap (at v 0))` does with a vector of optional texts
- a borrow of a parameter with no written type that is read through a collected iterator, as `(deref (at (collect (iter v)) 0))` reads one, when another call of the same closure passes one that returns plain text, such as `(fn () "q")`
- a borrow in the result of a trait method when that result is or holds a struct or an enum, or when the receiver or another argument can hold a borrow too, as `(show (fn () (build o)))` returns one with a trait method `build` that returns a car
- a borrow that a `local` closure returns from its own argument
- the result of a call of a closure that is not bound to a name, or that another call returned
- an inner borrow copied out of a pair
- a borrow copied out of one part of a value whose other part can hold a borrow too, as `(first p)` with `p` bound to `(pair "a" (as-str name))`
- a struct update that replaces one borrow and leaves out another when the struct's type gives them different lifetimes
- a borrow copied out of a map whose keys can hold a borrow too, unless the map is bound by `local` to a `hash-map` or a `sorted-map` form whose keys are all literals
- a borrow copied out of a collection in a field of a struct that is not bound to a name, as `(at (:items (assoc b :items (vec text))) 0)` reads one
- a borrow that `push!` stored in a captured collection
- a borrow that `set!` stored in a local or in a part of one, as `(set! c (->car (as-str name) 2019))` stores one in `c`
- a borrow read out of a generic struct that the program builds at more than one type, as `(:in (:in b))` reads one with `b` bound to `(->box (->box text))`
- a borrow of a temporary that a `let` keeps alive, as `(size (fn () v))` returns one with `v` bound to `(as-str (str "own"))`
- a parameter written as a bare `str` that the closure returns as it is, as `(size (fn () a))` returns one with `(a str)`, or in a collection, a generic struct or an enum, as `(size (fn () (vec a)))` and `(size (fn () (some a)))` do
- a borrow of a parameter that is itself a shared reference, as `(ref a)` with `(a (ref str))` returns one in a field of type `(ref (ref str))`
- the same borrow of a name that a `match` on a shared reference binds
- a borrow of a temporary of a collection, as in `(for-each (vec (str "a")) (fn (n) (size (fn () (as-str n)))))`

It also stays silent for a closure whose result holds an iterator, because the emitted closure leaves that type, and so its lifetime, to Rust: `total` in `(let (total (fn (make) (count (make)))) (total (fn () (iter names))))` accepts a borrow of a local `names`.

Rustc judges those closures, those of a call outside a function, and those passed to a trait or `impl` method that calls its parameter with a borrow of its own local.

A parameter of a closure bound by `local` without a written type whose borrow can reach the closure's result takes the same lifetime, because Rust gives an elided closure parameter a lifetime of its own that the result cannot borrow.

`(let (first (fn ((s (ref str))) s)) ...)` in `main` emits `let first = |s: &'static str| s;`, and the same closure in a function with the shared lifetime emits `|s: &'a str|`.

A call of such a closure that passes a borrow of a local value or of a temporary to a parameter whose borrow the closure returns is an error, `L0512`, because neither lifetime outlives the local: `first` in `(let (first (fn ((items (ref (vec int)))) (at items 0))) ...)` called as `(first years)` with a local `years`.

Its help suggests `defn`, whose result can borrow from its argument.

The closure returns a parameter's borrow when the parameter reaches its result through the forms that the `L0510` check follows, except that a call's result reaches the parameter when any argument that the result can borrow reaches it, as `maybe` reaches `(unwrap-or maybe "none")`, because the emitted closure gives the parameter that lifetime whenever it flows into the result.

`L0510` reports a call only when every such argument borrows a local, because a generic callee's result can borrow from one of its arguments alone.

A call through a `local` alias of the closure is a call of the closure: `(let (again first) (again years))` is `L0512`, its label and help name `first`, and a label on each alias says what it aliases, as ``` `again` is `first` ``` does.

A call that passes a borrow of a parameter that does not take the shared lifetime gets rustc's lifetime error.

Such a parameter is at most `FnMut`, so a `FnOnce` closure passed to it is an error, `L0509`.

A function-typed parameter of any other closure emits the `fn` pointer type, which accepts only a closure that captures nothing.

A function-typed parameter that the body stores in a struct field or an enum payload whose type holds a function type emits its own `fn` pointer type instead, as `make_sorter(key: fn(&User) -> u16, label: &str)` does, because Rust cannot coerce an `impl Fn` parameter to a `fn` pointer.

The rule holds when the body stores the parameter directly, through `local` bindings of it, inside a stored value such as `(some f)`, or as a result of a branch of an `if` or a `match` or the last form of a `do`.

Its argument is a named function or a closure that captures nothing.

A capturing closure written where such a field or payload is stored is an error, `L0511`.

A function type inside a field's or payload's type, as in `(option (fn () int))`, also emits a `fn` pointer, so a capturing closure stored inside such a field, as the payload of a case such as `some` or as an argument that a `rust` template's result holds, such as an element of `vec` or a side of `pair`, is the same error.

A closure bound by `local` and then stored counts as written where it is stored, through any number of `local` bindings, and the error points at the closure.

So does a closure that a branch of an `if` or a `match`, or the last form of a `do`, returns into such a field or payload, as in `(->spare :maker (some (if fresh (fn () (+ base 1)) count-doors)))`.

The check also covers a closure passed to a parameter that its function stores in such a field, as a positional constructor call such as `(->sorter (fn (someone) (+ (:age someone) bonus)) "by age")` does, and a closure passed to a closure bound by `local` that stores its parameter.
