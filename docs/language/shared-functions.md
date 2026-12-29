# Shared functions

## The rule

In Rust, each named function and each closure has a type of its own.

A struct shares a type parameter if two of its fields name the parameter, as `duo` does in `(defstruct (duo a) :first a :last a)`.

If two different functions reach the shared parameter through two fields of one struct value, the compiler writes the `fn` type once, as a cast on the function that the source writes first.

With `(defn seven () 7)`, `(defn eight () 8)` and `(defstruct (crew a) :lead a :others (vec a))`:

| Source | Emitted Rust |
| --- | --- |
| `(->duo seven eight)` | `make_duo(seven as fn() -> i64, eight)` |
| `(->duo :last eight :first seven)` | `Duo { last: eight as fn() -> i64, first: seven }` |
| `(->crew seven (vec eight))` | `make_crew(seven as fn() -> i64, vec![eight])` |
| `(->duo (fn () 1) (fn () 2))` | `make_duo((\|\| 1_i64) as fn() -> i64, \|\| 2)` |

A field can hold its function inside an option, a `vec`, a pair or the payload of an enum.

## Where no type is written

The emitted Rust holds no cast in each of these cases:

- One function reaches the parameter, even through each field: `(->duo seven seven)` emits `make_duo(seven, seven)`.
- Rust knows the type of the struct from its place, such as a `let` or a `def` with a written type, a parameter, a field with a declared type, or the result of a closure that goes to such a place.
- An earlier use can tell Rust the type of a local that starts empty: after `(let (held (vec)) (for-each held call) ...)`, `(push! held (->duo seven eight))` holds no cast. Only a use such as `(len held)` leaves the type open.
- Rust reads a `vec` of two different functions before every other function of the struct, because rustc gives such a `vec` the `fn` type: `(->crew :others (vec seven eight) :lead seven)` holds no cast. Rust reads a closure that is itself an argument of a call after the other arguments.
- A function that the source does not write in the struct value reaches the parameter, such as a `let`, a parameter, a stored function or the result of a call.
- A closure that captures a value reaches the parameter.
- One of the functions returns a function, because Rust has no `fn` type for its hidden result.

The receiver of a Rust method, the base of an `assoc` and an entry of a `hash-map` or a `sorted-map` are places whose type Rust does not know, so `(unwrap (some (->duo seven eight)))` emits `Some(make_duo(seven as fn() -> i64, eight)).unwrap()`.

## The constructor

A constructor stays generic over a type parameter that one of its parameters has as its whole type and that another parameter names, if each call of the constructor fills the type parameter with a function: `->duo` emits `fn make_duo<A>(first: A, last: A) -> Duo<A>`. With `impl Fn() -> i64` for each parameter, the two functions could not share the type.

The other type parameters of the constructor get the one type that every call agrees on, as in each other function.

If every call fills the type parameter with one type that holds the function, such as an option, the constructor names the `fn` type itself: a program whose only call is `(->duo (some seven) (some eight))` emits `fn make_duo(first: Option<fn() -> i64>, last: Option<fn() -> i64>)`. The call then needs no cast.

The same holds for `(defstruct (options a) :first (option a) :last (option a))`, whose constructor has no parameter of the type `a` itself.

`L0523` reports a choice between two calls of such a constructor as [closure choices](closure-choices.md) says for a function that returns a function.

## What the rule does not cover

rustc still refuses two functions that share a place outside one struct value, such as two struct values in one `vec` where only the second one takes a cast.

rustc also refuses the result of a function where a parameter or a field names the `fn` type, because the emitted result is `impl Fn`: with `(defn made () (->duo seven eight))`, `(made)` does not go to a parameter of the type `(duo (fn () int))`.
