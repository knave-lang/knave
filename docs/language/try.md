# Try

## Leave a function early

`(try expression)` emits `expression?`.

The value is a `result` or an `option`.

An `option` needs the enclosing function to return an `option`.

A `result` needs the enclosing function to return a `result` whose error is the value's error, or whose error is a program enum with exactly one case that holds the value's error.

The compiler emits `impl From` for each conversion a `try` uses, so `(try x)` emits `x?` and Rust converts the error.

The enum takes no type parameters, and the case holds one positional payload that is not a box.

A second case that holds the same error makes `try` report `L0437`, because the conversion cannot choose between them.

A `try` conversion needs the function's error type to be known. An unwritten signature fixes the error type to the first `try`'s error, so a function that converts errors writes a `type` signature naming the error enum. A conversion moves the error into the case and adds no context; `map-err` stays the way to add context.

When a `try` converts no error and it is the whole argument of the `result` enum's `ok` constructor, `Ok(x?)` has the same value as `x`. The compiler emits `x` instead, so `(defn half (text) (ok (try (parse text))))` emits `text.parse::<i64>()`. A `try` that converts an error keeps `Ok(x?)`.

Conversion belongs to the compiler: only type inference knows the enclosing function's error type, and only the compiler emits a Rust `impl From`. A macro sees the cases an enum is written with, but not the function's inferred error.

`try` targets the nearest `fn`, as `recur` does. Inside a lambda it leaves the lambda, as Rust's `?` leaves a closure. A `try` outside every `fn` is an error, and in macro code it is the compile-time error for a form that only exists at runtime.

Programs read functionally through two prelude forms over `try`, as `loop` is over `recur`:

```lisp
(let-try (tokens (tokenize source)) (evaluate tokens))
(try-> source tokenize evaluate)
```

`let-try` takes the binding list of `let` and wraps each value in `try`, so `(let-try (a (parse left) b (parse right)) (ok (+ a b)))` expands to `(let (a (try (parse left)) b (try (parse right))) (ok (+ a b)))` and emits a `let` statement with `?` for each binding.

It reports `L0334`, `L0335` and `L0336` for its own form, and their helps name `let-try`.

`try->` threads a value through calls and applies `try` to every step except the last: `(try-> x f g)` is `(g (try (f x)))`, and `(try-> x f)` is `(f x)`.

`ok-or` turns an `option` and an error value into a `result`, and `map-err` converts an error.
