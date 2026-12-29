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

When the function's result holds a borrow and its parameters hold none, that borrow is `'static` in the `fn` type.

With `(defn yes () "yes")` and `(defn no () "no")`, `(->duo yes no)` emits `make_duo(yes as fn() -> &'static str, no)`.

When a parameter holds a borrow, the `fn` type names no `'static`: two functions over a `(ref str)` that return it emit `as fn(&str) -> &str`.

The same rule holds in the type of a struct that shares a type parameter: a parameter of the type `(duo (fn () (ref str)))` emits `Duo<fn() -> &'static str>`.

It also holds in the type of a struct or an enum that holds such a struct at any depth: with `(defstruct (nest a) :in (duo a) :size int)`, `(->nest (->duo yes no) 1)` calls a constructor that returns `Nest<fn() -> &'static str>`.

## Where no type is written

The emitted Rust holds no cast in each of these cases:

- One function reaches the parameter, even through each field: `(->duo seven seven)` emits `make_duo(seven, seven)`.
- Rust knows the type of the struct from its place, such as a `let` or a `def` with a written type, a parameter, a field with a declared type, or the result of a closure that goes to such a place.
- An earlier use can tell Rust the type of a local that starts empty: after `(let (held (vec)) (for-each held call) ...)`, `(push! held (->duo seven eight))` holds no cast. Only a use such as `(len held)` leaves the type open.
- Rust reads a `vec` of two different functions before every other function of the struct, because rustc gives such a `vec` the `fn` type: `(->crew :others (vec seven eight) :lead seven)` holds no cast. Rust reads a closure that is itself an argument of a call after the other arguments.
- A function that the source does not write in the struct value reaches the parameter, such as a branch of an `if` or a `match`, a `let`, a parameter, a stored function or the result of a call.
- A closure that captures a value reaches the parameter.
- One of the functions returns a function, because Rust has no `fn` type for its hidden result.

The receiver of a Rust method, the base of an `assoc` that writes no function and an entry of a `hash-map` or a `sorted-map` are places whose type Rust does not know, so `(unwrap (some (->duo seven eight)))` emits `Some(make_duo(seven as fn() -> i64, eight)).unwrap()`.

## The constructor

A constructor stays generic over a type parameter that one of its parameters has as its whole type and that another parameter names, if each call of the constructor fills the type parameter with a function: `->duo` emits `fn make_duo<A>(first: A, last: A) -> Duo<A>`. With `impl Fn() -> i64` for each parameter, the two functions could not share the type.

The other type parameters of the constructor get the one type that every call agrees on, as in each other function.

If every call fills the type parameter with one type that holds the function, such as an option, the constructor names the `fn` type itself: a program whose only call is `(->duo (some seven) (some eight))` emits `fn make_duo(first: Option<fn() -> i64>, last: Option<fn() -> i64>)`. The call then needs no cast. With functions that return a text literal, the constructor names `fn() -> &'static str`.

The same holds for `(defstruct (options a) :first (option a) :last (option a))`, whose constructor has no parameter of the type `a` itself.

`L0523` reports a choice between two calls of such a constructor as [closure choices](closure-choices.md) says for a function that returns a function.

## What the rule does not cover

The rule casts one function, and only one that the source writes in the struct value itself. rustc still refuses these struct values where Rust does not know the type of the struct from its place:

- The function that Rust reads first is written in the struct, and a later one comes from a branch, a `let` or a stored function. With `(def chosen (if true seven eight))`, rustc refuses `(->duo seven chosen)` and `(->duo seven (if flag eight seven))`.
- A `let` holds the first function and the second one is another function, as in `(let (f seven) (->duo f eight))`.
- One field is an option of a pair that holds two functions, and another field holds a third one: with `(defstruct (trio a) :pair (option (pair a a)) :last a)`, rustc refuses `(->trio (some (pair seven eight)) seven)`.
- The functions return functions, as in `(->duo (fn () (fn () 1)) (fn () (fn () 2)))`.

The order of the fields decides the first case: `(->duo chosen seven)` and `(->duo (if flag eight seven) seven)` run, because `chosen` and the `if` have the `fn` type.

rustc also refuses these struct values in every place:

- One of two different functions is a parameter of the enclosing function or the result of a call, because the emitted type is `impl Fn`.
- One of the functions is a closure that captures a value.

With `(defstruct (solo a) :item a)` and `(defstruct (solos a) :s (solo a) :last a)`, rustc refuses a function inside the constructor of another struct, as in `(->solos (->solo seven) eight)`. It does so if every call of the inner constructor passes a function and the call uses no label, because the emitted result of `->solo` is then `Solo<impl Fn() -> i64>`.

`(->solos (->solo :item seven) eight)` runs, and so does the first program if the file also holds `(->solo 1)`.

rustc also refuses an `assoc` that writes a function, or a value that holds one, into a struct value of functions, as in `(assoc (->duo seven eight) :last seven)`, also when the base is a local.

Such an `assoc` runs where it goes directly to a function or a constructor that names the `fn` type. `(assoc (->duo seven seven) :last seven)` runs too, because one function reaches the parameter.

A function whose body only builds the struct value from its parameters, with a label for each field, is a constructor too: `(defn both (x y) (->duo :first x :last y))` takes two functions, as in `(both seven eight)`.

rustc still refuses two functions that share a place outside one struct value, such as two struct values in one `vec` where only the second one takes a cast.

rustc also refuses the result of a function where a parameter or a field names the `fn` type, because the emitted result is `impl Fn`: with `(defn made () (->duo seven eight))`, `(made)` does not go to a parameter of the type `(duo (fn () int))`.

The result of a constructor that names the `fn` type itself has the same limit, so `(->options (some seven) (some eight))` does not go to a parameter of the type `(options (fn () int))`.

The constructor of a struct that holds a sharing struct is such a constructor if every call passes functions. rustc then refuses `(->deep (->nest (->duo seven eight) 1) 2)` with `(defstruct (deep a) :nest (nest a) :name int)`, and a call that passes `(->nest (->duo seven eight) 1)` to a function. With `yes` and `no`, both run, because the emitted result names the `fn` type.

rustc also refuses the constructor of `(defstruct job :act (duo (fn () (ref str))))`, because the emitted result `Job<'_>` names a lifetime that no parameter gives. With `(fn () int)` in the field, the constructor runs.
