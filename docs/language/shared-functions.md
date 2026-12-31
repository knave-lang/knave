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

### What the `let` rule does not cover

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

## Two functions in one struct value

A struct shares a type parameter if two of its fields name the parameter, as `duo` does in `(defstruct (duo a) :first a :last a)`.

If the source writes two different functions in one struct value, and they reach the shared parameter through two fields, the compiler writes the `fn` type once, as a cast on the function that the source writes first.

This section promises the shapes that it shows. The examples also use these definitions:

- `(defn yes () "yes")` and `(defn no () "no")`
- `(def chosen (if flag seven eight))`
- `(defstruct (crew a) :lead a :others (vec a))` and `(defstruct (couple a) :first a :last (option a))`
- `(defstruct (mix a b) :one a :two (pair a b))`
- `(defenum (row a) (full a a) empty)` and `(defstruct (table a) :top (row a) :last a)`

| Source | Emitted Rust |
| --- | --- |
| `(->duo seven eight)` | `make_duo(seven as fn() -> i64, eight)` |
| `(->duo :last eight :first seven)` | `Duo { last: eight as fn() -> i64, first: seven }` |
| `(->duo (fn () 1) (fn () 2))` | `make_duo((\|\| 1_i64) as fn() -> i64, \|\| 2)` |
| `(->crew seven (vec eight))` | `make_crew(seven as fn() -> i64, vec![eight])` |
| `(->couple seven (some eight))` | `make_couple(seven as fn() -> i64, Some(eight))` |
| `(->mix seven (pair eight 1))` | `make_mix(seven as fn() -> i64, (eight, 1))` |
| `(->table (row/full seven eight) seven)` | `make_table(Row::Full(seven as fn() -> i64, eight), seven)` |

When the function's result holds a borrow and its parameters hold none, that borrow is `'static` in the `fn` type: `(->duo yes no)` emits `make_duo(yes as fn() -> &'static str, no)`.

When a parameter holds a borrow, the `fn` type names no `'static`: two functions over a `(ref str)` that return it emit `as fn(&str) -> &str`.

The same rule holds in the type of a struct that shares a type parameter: a parameter of the type `(duo (fn () (ref str)))` emits `Duo<fn() -> &'static str>`.

It also holds in the type of a struct or an enum that holds such a struct at any depth: with `(defstruct (nest a) :in (duo a) :size int)`, `(->nest (->duo yes no) 1)` calls a constructor that returns `Nest<fn() -> &'static str>`.

The receiver of a Rust method, the base of an `assoc` that writes no function and an entry of a `hash-map` or a `sorted-map` are places whose type Rust does not know. `(unwrap (some (->duo seven eight)))` emits `Some(make_duo(seven as fn() -> i64, eight)).unwrap()`.

### Where no cast is written

The emitted Rust holds no cast in each of these cases:

- One function reaches the parameter through each field, also a closure that captures a value: `(->duo seven seven)` emits `make_duo(seven, seven)`.
- Rust knows the type of `(->duo seven eight)` from its place: a `let` or a `def` with a written type, a parameter, a field with a declared type, or the result of a closure that goes to such a place.
- The result of the enclosing function names the `fn` type, because a parameter is a borrow: `(defn give ((s (ref str))) (->duo seven eight))` emits `fn give(s: &str) -> Duo<fn() -> i64>`. The cast stays where the result names `impl Fn`, as in `(defn give () (->duo seven eight))`, and where the result is an iterator of such structs.
- The enclosing function returns the closure that builds the struct: `(defn give () (fn () (->duo seven eight)))` emits `fn give() -> impl Fn() -> Duo<fn() -> i64>`. The closure can also be a side of a `pair` or the end of a `loop`. In every other holder and in a branch of an `if`, it keeps the cast, as in `(some (fn () (->duo seven eight)))`.
- That closure can also be an element of a tuple that a `rust` template of your own writes, whatever the other elements are, as in `({0}, {1} + 1_i64)`. The tuple writes its arguments once and in order: `({1}, {0})` keeps the cast.
- An earlier branch of an `if` or a `match` gives a function's result its type, or an earlier end of a `loop` does: `(if flag held (->duo seven eight))`, where the parameter `held` has the type `(duo (fn () int))`. If the earlier branch holds the cast, the later one needs none.
- A later branch of a field of another struct holds no cast either: `(->nest :in (if flag (->duo seven eight) (->duo eight seven)) :size 1)` holds one cast. A later branch can still repeat the cast in another place, such as `(some (if flag (->duo seven eight) (->duo eight seven)))`.
- An earlier use can tell Rust the type of a local that starts empty: after `(let (held (vec)) (for-each held call) ...)`, `(push! held (->duo seven eight))` holds no cast. Only a use such as `(len held)` leaves the type open.
- Rust reads a `vec` of two different functions before every other function of the struct: `(->crew :others (vec seven eight) :lead seven)` holds no cast, because rustc gives such a `vec` the `fn` type. This holds for named functions and for closures whose result borrows no parameter.
- Rust reads a closure that is itself an argument of a call after the other arguments, so `(->crew (fn () 1) (vec seven eight))` holds no cast either.
- The function that Rust reads first is a stored function, or a branch of an `if` or a `match`: `(->duo chosen seven)`, `(->crew chosen (vec seven eight))` and `(->duo (if flag eight seven) seven)`. Such a function has the `fn` type already.

A `rust` template of your own that receives two functions or a returned closure can hold a cast that rustc does not need. This does not happen in a `vec![...]` of its arguments or in such a tuple. `Vec::from([{0}, {1}])` is an example.

### A function read from a field

A function that is read from a field is a reference to the function.

With `(defstruct (solo a) :item a)` and a local `kept` that holds `(->solo seven)`, `(->duo (:item kept) (:item kept))` runs where a `match` takes it apart, because both fields read one place.

The struct value then holds two references, so rustc refuses it where a parameter names the `fn` type, as in `(call (->duo (:item kept) (:item kept)))`.

`L0401` reports such a reference beside any other function, as in `(->duo (:item kept) eight)`.

### The constructor

A constructor stays generic over a type parameter that one of its parameters has as its whole type and that another parameter names, if each call of the constructor fills the type parameter with a function: `->duo` emits `fn make_duo<A>(first: A, last: A) -> Duo<A>`. With `impl Fn() -> i64` for each parameter, the two functions could not share the type.

The other type parameters of the constructor get the one type that every call agrees on, as in each other function.

If every call fills the type parameter with one type that holds the function, such as an option, the constructor names the `fn` type itself: a program whose only call is `(->duo (some seven) (some eight))` emits `fn make_duo(first: Option<fn() -> i64>, last: Option<fn() -> i64>)`. The call then needs no cast. With functions that return a text literal, the constructor names `fn() -> &'static str`.

The same holds for `(defstruct (options a) :first (option a) :last (option a))`, whose constructor has no parameter of the type `a` itself.

A function is a constructor too if its body is one struct value with a label for each field, each field stores a parameter by itself, and each parameter is stored in exactly one field: `(defn both (x y) (->duo :first x :last y))` takes two functions, as in `(both seven eight)`.

`L0523` reports a choice between two calls of such a constructor as [closure choices](closure-choices.md) says for a function that returns a function.

### What the rule does not cover

rustc can still refuse every other struct value of two functions. The lists below name the known shapes.

rustc refuses these struct values where Rust does not know the type of the struct from its place:

- The function that Rust reads first is written in the struct, and a later one comes from a branch, a `let` or a stored function, as in `(->duo seven chosen)` and `(->duo seven (if flag eight seven))`.
- A `let` holds the first function and the second one is another function, as in `(let (f seven) (->duo f eight))`.
- One field is an option of a pair that holds two functions, and another field holds a third one: with `(defstruct (trio a) :pair (option (pair a a)) :last a)`, rustc refuses `(->trio (some (pair seven eight)) seven)`.
- The functions return functions, as in `(->duo (fn () (fn () 1)) (fn () (fn () 2)))`.
- Rust reads a `vec` of two closures first, and the closures return a borrow of their parameter. The next example shows the shape.

With `(defn keep ((s (ref str))) s)` and `(defrule closures (() (vec (fn ((s (ref str))) s) (fn ((s (ref str))) s))))`, rustc refuses `(->crew :others (closures) :lead keep)`.

It also refuses `(->crew (fn ((s (ref str))) s) (closures))`, because Rust reads the first closure after the `vec`.

`(->crew keep (closures))` runs.

rustc also refuses these struct values in every place:

- One of two different functions is a parameter of the enclosing function or the result of a call, because the emitted type is `impl Fn`.
- One of two different functions is a closure that captures a value.

With `(defstruct (solos a) :s (solo a) :last a)`, rustc refuses a function inside the constructor of another struct, as in `(->solos (->solo seven) eight)`. It does so if every call of the inner constructor passes a function and the call uses no label, because the emitted result of `->solo` is then `Solo<impl Fn() -> i64>`. `(->solos (->solo :item seven) eight)` runs.

With `(defstruct (two a b) :p a :q a :r b)`, a function can also fill the second type parameter. rustc then refuses two shapes where a parameter names the `fn` type of each field:

- `(->two seven eight (fn () 3))` goes to the parameter, every call of `->two` passes a function to `:r`, and the call uses no label. The emitted result is then `Two<A, impl Fn() -> i64>`.
- A `let` holds the struct value and the local goes to the parameter, as in `(let (t (->two seven eight eight)) (show t))`, also with labels. Rust then gives `:r` the type of the one function.

`(show (->two :p seven :q eight :r seven))` runs.

rustc also refuses `(->two seven eight yes)` in every place if every call of `->two` passes a function to `:r` and the call uses no label, because `yes` returns a text literal. `(->two :p seven :q eight :r yes)` runs.

rustc also refuses an `assoc` that writes a function, or a value that holds one, into a struct value of functions, as in `(assoc (->duo seven eight) :last seven)`, also when the base is a local.

`(assoc (->duo seven eight) :first eight)` runs where it goes directly to a parameter of the type `(duo (fn () int))`. `(assoc (->duo seven seven) :last seven)` runs too, because one function reaches the parameter.

Outside one struct value and [one `let`](#two-functions-in-one-let), rustc still refuses two functions that share a place, such as two struct values in one `vec` where only the second one takes a cast.

rustc also refuses the result of a function where a parameter or a field names the `fn` type, because the emitted result is `impl Fn`: with `(defn made () (->duo seven eight))`, `(made)` does not go to a parameter of the type `(duo (fn () int))`.

The result of a constructor that names the `fn` type itself has the same limit, so `(->options (some seven) (some eight))` does not go to a parameter of the type `(options (fn () int))`.

The constructor of a struct that holds a sharing struct is such a constructor if every call passes functions. rustc then refuses `(->deep (->nest (->duo seven eight) 1) 2)` with `(defstruct (deep a) :nest (nest a) :name int)`, and a call that passes `(->nest (->duo seven eight) 1)` to a function. With `yes` and `no`, both run, because the emitted result names the `fn` type.

rustc also refuses the constructor of `(defstruct job :act (duo (fn () (ref str))))`, because the emitted result `Job<'_>` names a lifetime that no parameter gives. With `(fn () int)` in the field, the constructor runs.
