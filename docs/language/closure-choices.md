# Closure choices

## Functions with a type of their own

An `if` or a `match` whose branches or arms give two functions that Rust cannot give one type is `L0523`, whether the choice is returned, bound or passed on.

`(if flag (fn (y) (+ v y)) (fn (y) (- v y)))` is the error.

The compiler never adds a `Box` to join two types.

Rust gives a type of its own to each capturing closure, to each function-typed parameter of a named function and to each closure that a call returns, except as the rules below say.

Two such functions, or one of them beside any other function, are `L0523`.

## Functions that share a type

Named functions and closures that capture nothing coerce to one `fn` pointer, so `(if flag (fn () 1) (fn () 2))` compiles.

A choice that gives the same closure in every branch, such as `(if flag make make)`, compiles.

## Parameters

A parameter that the body stores in a field or a payload whose type holds a function type is a `fn` pointer, so with `(defstruct c :f (fn () int))`, `(defn go (flag (f (fn () int)) (g (fn () int))) (->c (if flag f g)))` compiles.

The function-typed parameters of a closure that a `let` binds without a written type, and that the program only calls, are all `&dyn Fn`. So `(fn (f g) ((if flag f g)))` compiles, but one of them beside any other function is `L0523`.

In any other closure, a function-typed parameter is a `fn` pointer.

A pattern borrows a function out of a parameter that the compiler emits as a reference, such as `o` in `(defn pick (flag o) (match o ((some g) ((if flag g next))) (none 0)))`, so `g` is `&fn`.

Two such borrowed functions compile, and so does one beside a `&dyn Fn` parameter of a closure, but one beside any other function is `L0523`.

## Calls

A call of a function inside the function's own body gives the type that the function returns, when the call is the last thing that the body does and passes on the same function parameters.

So `(defn down (n) (if (= n 0) (fn () n) (down (- n 1))))` compiles, and so does a trait method that ends with such a call of itself on `self`.

Two functions that call each other still return two types, so a choice between a closure that captures and a call of the other function is `L0523`.

A function that comes out of a call of a function value is a `fn` pointer, when the function value is a parameter, a field, a local with a written type or itself the result of a call.

So with `make` a `(fn (int) (fn () int))`, `(if flag (make 1) (fn () 5))` compiles, and `(if flag (make 1) (fn () year))` is `L0523`.

Two calls of one function that returns a closure compile when Rust gives both calls the same type arguments.

So with `(defn counter (items) (fn () (len items)))`, which borrows its argument, a call that passes a `(vec int)` and one that passes a `(ref (vec int))` compile together, but a `(ref str)` beside a `string` is `L0523`.

## What the check follows

The check follows a function through a `let`, a pattern, a field, a call of a generic function and a value such as a `pair`, an `option` or a `vec` that holds it.

It also follows a function that `try` takes out, that `assoc` keeps in a struct, that `set!` gives to a local or to a part of a local that held none, or that `recur` gives to a loop parameter that started with none.

The place of the `set!` or the `recur` does not matter, because the local has one type.

## Choices that the check does not report

The check reports a choice only when it is certain that Rust cannot join the two functions, so another choice can still fail in rustc.

The cases that follow are examples, not the full set.

The check stays silent, and rustc reports `E0308` unless the case names another code, for each of these:

- a call of a function inside its own body that is not the last thing that the body does, when the compiler emits a parameter of the function as a reference, as in `(defn acc (n x) (let (r (if (= n 0) (fn () n) (acc (- n 1) x))) (println (len x)) r))`, which is `E0792`
- a call of a function inside its own body that passes on a different function, as in `(defn give (n (f (fn () int))) (if (= n 0) f (give (- n 1) (fn () n))))`
- a call of the function that holds the choice beside a function that it does not return, as in `(defn down (n) (println ((if (> n 0) (down (- n 1)) (fn () 1)))) (fn () n))`
- two iterators whose closures differ
- a function that a call such as `push!` puts into a value
- two values such as `(some (fn () 1))` and `(some (fn () 2))`, or two such `vec` calls, that hold different named functions or closures that capture nothing, because a written type can still make those one type
- such a value beside one from a call that takes a borrow or from a call of a function value
- the result of a call of a closure that an earlier choice gives, such as `(make 1)` with `make` bound to `(if flag (fn (k) (adder k)) (fn (k) (adder 4)))`, where `adder` returns a closure
- two calls that pass different functions to a function that returns a closure, where each passed function captures nothing or is a `fn` pointer, because a binding with a written type can make those one type
- a function that comes out of a local with no written type before a later `set!` fills the local, beside a plain function, because rustc gives the local the type of that one function and refuses the `set!`
- a `let` that binds a `pair` holding a capturing closure `f`, both as `(pair 1 f)` and as `(if flag (pair 1 f) (pair 2 f))`, because the emitted `let` has a type with a `fn` pointer
- a `let` with a written function type whose value is a closure that captures, as in `(let ((f (fn () int)) (fn () n)) f)`, or a choice that gives such a closure or one that a call returns
