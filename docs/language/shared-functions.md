# Shared functions

In Rust, each named function and each closure has a type of its own.

A place is a `let`, a vector or map element, a field, an enum payload, a branch or a loop binding.

If a second function without captures reaches the place of a first function, the compiler writes the `fn` type once, so that both fit. [What the rule does not cover](#what-the-rule-does-not-cover) lists the known exceptions. The second function reaches the place through `set!`, `push!`, a sibling element, field or argument, a branch or a loop.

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

If a local is called with a function, and the function in the local also shares a place with another function, the local takes its type on its `let`. Without that type, the call fixes the Rust type of the local to that one argument.

With `(defn once ((give (fn (int) int))) (give 1))` and `(defn twice ((give (fn (int) int))) (give 2))`, the program `(let (run twice held once) (run next-one) (set! held run) ...)` emits `let run: fn(fn(i64) -> i64) -> i64 = twice;`. If the local holds the function of another local, the first of them takes the type.

Each branch takes its own cast.

A payload that holds its own enum shares the place of the function beside it, also through the `Box` that the compiler adds. With `(defenum (chain a) (link a (chain a)) end)`, the program `(chain/link seven (chain/link eight chain/end))` emits `Chain::Link(seven as fn() -> i64, Box::new(Chain::Link(eight, Box::new(Chain::End))))`.

A `fn` pointer in the inner case counts as a second function there: with `(def chosen (if c seven eight))`, a `let` that starts as `chain/end` and takes `(chain/link seven (chain/link chosen chain/end))` through `set!` gets the type.

Labels count in the order that the source writes them. With `(defenum (crate a) (packed :first a :last a))`, the payload `(crate/packed :last seven :first eight)` takes its cast at `seven`.

In the result of a `defn`, each holder that fills a type parameter takes its own cast, because rustc checks each one against the `impl Fn` of the result: `(defn two-options () (row/two (some seven) (some eight)))` with `(defenum (row a) (two a a))` emits `Row::Two(Some(seven as fn() -> i64), Some(eight as fn() -> i64))`.

If a call passes a `vec` straight to a parameter that borrows it, the first function in the `vec` takes the cast, even if no second function reaches it. The emitted parameter is a slice, and rustc does not carry the type of a slice to the elements of `&vec![..]`. With `(defn hold (x) (println (len x)))`:

- `(hold (vec (some seven) (some eight)))` emits `hold(&vec![Some(seven as fn() -> i64), Some(eight)])`
- `(hold (vec seven))` emits `hold(&vec![seven as fn() -> i64])`

If the compiler writes the type of a `let` for another reason, such as an `int`, the type names the `fn` type of each function that is or becomes a `fn` pointer. With `held` out of a `let` that binds it to `(pair eight 8)`, a second `let` of `(chain/link held (chain/link (pair seven 6) chain/end))` gets the type `Chain<(fn() -> i64, i64)>`.

A loop with two or more bindings casts the function that `recur` passes, because Rust's destructuring assignment does not coerce: `(loop (held (some nine) turns 0) ... (recur (some seven) (+ turns 1)))` emits `(held, turns) = (Some(seven as fn() -> i64), turns + 1)`.

If the parameters of the type hold no borrow, each borrow of its result is `'static`: with `(defn first-name () "first")`, the type is `fn() -> &'static str`.

## Closures that return a borrow

rustc gives the parameter and the result of `(fn ((text (ref str))) text)` different lifetimes, unless the closure stands where Rust already knows its `fn` type. So if a second function reaches the place of such a closure, the closure takes the type itself. With `(defn same ((text (ref str))) text)`:

- `(vec same (fn ((text (ref str))) text))` emits `vec![same, (|text: &str| text) as fn(&str) -> &str]`
- a branch, an arm and a value that `recur` passes in a loop with two or more bindings take the same cast
- a closure that comes out of a positional constructor takes the cast in the call of the constructor: `make_shelf((|text: &str| text) as fn(&str) -> &str, 0)`

A `let` that holds the place takes the type instead, as for every other function. In a `vec` that starts with such a closure or with a `fn` pointer, no later closure takes a cast.

## Constructors

The examples use `(defstruct (shelf a) :item a :size int)`.

A positional constructor that every call passes a function to emits `fn make_shelf(item: impl Fn() -> i64, size: i64) -> Shelf<impl Fn() -> i64>`.

The constructor keeps its type parameter in these cases:

- two fields share the type parameter, and the call passes a function itself to one of them: `(->duo seven eight)` with `(defstruct (duo a) :first a :last a)` emits `fn make_duo<A>(first: A, last: A) -> Duo<A>`
- a second function shares a place with a function in the result of the constructor
- a written `fn` type reaches that result, as in a `def`: `(def stored (->shelf seven 1))` emits a static of type `Shelf<fn() -> i64>` and `fn make_shelf<A>(item: A, size: i64) -> Shelf<A>`
- the struct goes into a field or a payload declared with a `fn` type
- the struct goes into a `let` whose type the compiler writes for another reason, such as an `int` beside the function: `(let (held (vec)) (push! held (->tagged seven 1)) ...)` with `(defstruct (tagged a b) :action a :label b)`
- a parameter holds a borrow, or takes a named function that returns one, because rustc would then see an `impl Fn` parameter and an `fn` result: `(->labeled seven "a")` with `(defstruct (labeled a b) :item a :label b)`

If the call passes only holders of functions to the fields that share the type parameter, and no other case applies, the parameters take the `fn` type:

- `(->duo (some seven) (some eight))` emits `fn make_duo(first: Option<fn() -> i64>, last: Option<fn() -> i64>) -> Duo<Option<impl Fn() -> i64>>`
- `(->options (some seven) (some eight))` with `(defstruct (options a) :first (option a) :last (option a))` emits `fn make_options(first: Option<fn() -> i64>, last: Option<fn() -> i64>) -> Options<impl Fn() -> i64>`

The case of a borrow does not cover a closure that returns a borrow of its parameter and reaches the place alone. rustc reports that call, as [What the rule does not cover](#what-the-rule-does-not-cover) says.

With `(let (held (->shelf seven 0)) (set! (:item held) eight) ...)`, the constructor emits `fn make_shelf<A>(item: A, size: i64) -> Shelf<A>` and `let mut held: Shelf<fn() -> i64> = make_shelf(seven, 0);`.

## Where no type goes

A `let`, a vector or an argument that a `fn` pointer enters first, such as the value of a `def`, gets no type: `(let (action chosen) (set! action seven) ...)` with `(def chosen (if c seven eight))` emits `let mut action = *CHOSEN;`. [What the rule does not cover](#what-the-rule-does-not-cover) names the exception.

A place that only one function reaches gets no type, except in these cases:

- the function takes a function and no call says which, as in `(vec run-it)` with `(defn run-it ((action (fn () int))) (action))`
- the function stands in a `vec` that a call passes straight to a parameter that borrows it, as [Where the type goes](#where-the-type-goes) says

A `vec` of only bare names and closures gets no type, because rustc finds their common type: `(vec nine seven)` emits `vec![nine, seven]`. The exception is a [closure that returns a borrow](#closures-that-return-a-borrow) of its parameter.

rustc checks a later element of another form, such as an `if`, against the type of the first element. The first element then takes a cast: `(vec nine (if c seven eight))` emits `vec![nine as fn() -> i64, if c { seven } else { eight }]`.

## What the rule does not cover

In the branches of an `if` or the arms of a `match`, `knave` reports a second function as `L0523` where [closure choices](closure-choices.md) says that the check is certain. Everywhere else, rustc reports the cases of this section.

`L0523` also covers two choices that a `fn` type would fit:

- a function that comes out of a positional constructor, beside a second function: `(if c item eight)` with `item` out of `(->shelf seven 0)`
- a constructed struct beside the result of a `defn` that returns one: `(if c (give) (->menu (vec) 1))` with `(defstruct (menu a) :entries (vec a) :size int)` and `(defn give () (->menu (vec seven) 1))`

`knave` sees no closure type of its own in the struct if the constructor keeps its type parameter, because another call passes a value of another type or because the struct also holds a borrow. rustc then reports such a choice in place of `L0523`.

With `(println (:size (->shelf next-one 2)))` earlier in the program and `(defn next-one ((n int)) (+ n 1))`, rustc reports `(if c (some item) (some mk2))` with `item` out of `(->shelf mk 1)`, where `mk` and `mk2` each return a closure.

A closure that captures has no `fn` type, so rustc reports a second function beside it, also in two fields of one constructed struct, as in `(->options (some seven) (some (fn () n)))`. rustc also reports such a closure alone in a place whose type the compiler writes, as in `(->shelf (some (fn () n)) 1)`.

A `defn` that borrows a parameter and returns a function in a holder writes the `fn` type of that function in its result, such as `Option<fn() -> i64>`. rustc reports such a `defn` when the function is a closure that captures, as in `(defn later (badge) (some (fn () (:size badge))))`.

rustc also reports a second function in these cases:

- **A function parameter of a `defn` beside any other function**, when every call passes functions, because each such parameter is an `impl Fn` of its own. The other function is a second parameter, a named function or a closure: `(defn both (x y) (vec x y))` fails for `(both seven eight)` and for `(both seven seven)`.
- **A named function that `recur` passes to a function parameter of a `defn`**, and a function parameter that a `defn` adds to a `vec` parameter with `push!`, for the same reason.
- **A function read from a field or an element**, beside a second function in a `vec`, a `hash-map` or a positional constructor, because the emitted Rust borrows the read function: `(let (x (->shelf seven 1)) (vec (:item x) eight))`. A `push!` of the second function to that `vec` fails too.
- **The result of a `defn` that returns a function or a holder of one**, as in `(let (slot (pick)) (set! slot (some eight)))` with `(defn pick () (some seven))`, because `pick` returns `Option<impl Fn() -> i64>`.
- **A named function that changes a parameter with no written type, beside a function that does not**, in a branch or an arm, as in `(some (if c raised! same))` with `(defn raised! (n) (set! n (+ n 1)) n)`, because only the first takes a mutable borrow.
- **Two functions after an empty holder in a recursive enum**, because the cast at the first does not reach the second through the added `Box`:
  - The value goes to a `match`, a `vec`, a `hash-map`, a holder, an enum payload or an `assoc`, as in `(match (chain/link none (chain/link (some seven) (chain/link (some eight) chain/end))) ...)`.
  - The program compiles where a `let` binds the value, or where a `defn` takes or returns it.
- **A plain function after a `fn` pointer, each in a holder, in one new value**, because the place gets no type. With the `chosen` of [Where no type goes](#where-no-type-goes), the value is one of these:
  - a choice that goes inside an empty holder, as in `(let (held (vec)) (push! held (if c (some chosen) (some seven))) ...)`
  - an enum case that replaces the same case with empty holders, as in `(let (held (row/two none none)) (set! held (row/two (some chosen) (some eight))) ...)`
- **Two functions that each return a closure or an iterator**, as in `(vec mk mk2)` with `(defn mk () (fn () 3))` and `(defn mk2 () (fn () 4))`, because each result has a type of its own. The same holds for a closure whose result is an iterator, a closure that captures, or the result of a call such as `(mk)`.

rustc also reports these functions with no second function beside them:

- **A local that two calls pass different functions to**, when the function in the local shares no place and one of the passed functions has a parameter: `(let (run twice) (run (fn (n) (+ n 3))) (run next-one))`, because the first call fixes the Rust type of the local.
- **A function that returns a closure or an iterator, in a place whose type the compiler writes**, because the written type does not name the `impl` result: `(loop (held (some mk) turns 0) (if (= turns 1) (some? held) (recur held (+ turns 1))))`. The two paragraphs after this list name the places.
- **A closure that returns a struct in which a positional constructor puts a closure, in such a place**, for the same reason, as in `(set! h (fn () (->shelf (fn () 4) 1)))`.
- **A function parameter whose function returns a borrow, in the result of a `defn`**, as in `(defn keep (action) (some action))` with `(keep first-name)`, because the emitted result names no lifetime of the parameter.
- **A closure whose result borrows its parameter, alone in its place**, because rustc gives the parameter and the result of the closure different lifetimes:
  - The place is an element of a `vec` or a `hash-map`, a holder, an enum payload or an argument of a positional constructor, as in `(vec (fn ((t (ref str))) t))`, `(some (fn ((t (ref str))) t))` and `(->shelf (fn ((t (ref str))) t) 0)`.
  - The result is a borrow, or a closure or an iterator that captures one. If the result is such a closure, the place can also be a `let`.
  - The program compiles where the closure takes a written `fn` type, such as in a `def`, beside a second function, or in a holder whose field is declared as that holder.
- **A closure whose text parameter has no written type, in a place that stores it**, because the emitted closure takes the unsized `str`:
  - The place is a holder, an element of a `vec`, a `def`, an argument of a positional constructor, or a `let` that `set!` gives a second closure, as in `(some (fn (t) (width t)))` with `(defn width ((t (ref str))) (len t))`.
  - The program compiles where the closure names the type, as in `(fn ((t (ref str))) (width t))`, or stands alone in a `let`.
- **A closure that takes a function and returns it**, as in `(let (h (fn ((g (fn () int))) g)) ...)`, for the same reason, because the closure borrows the function.
- **The result of a `defn` that returns a function or a holder of one, in a place whose type the compiler writes**, because `(defn made () (some seven))` returns `Option<impl Fn() -> i64>` and the place takes `Option<fn() -> i64>`:
  - The place is a parameter of another `defn`, an argument of a positional constructor, a loop binding or a `def`, as in `(shown (made))` with `(defn shown (value) (some? value))`, and `(def stored (made))`.
  - A `defn` that returns the function itself, as `(defn give () seven)`, has the same limit, as in `(->shelf (some (give)) 1)` and `(loop (held (give) turns 0) (if (= turns 1) turns (recur held (+ turns 1))))`. A `defn` that takes the function bare compiles, as in `(call-it (give))` with `(defn call-it (value) (value))`.
- **A function parameter of a `defn`, in a place whose type the compiler writes**, when every call passes functions, because the parameter is an `impl Fn`:
  - The place is a loop binding, or a holder that goes to another `defn` or to a positional constructor, as in `(defn pass-on (f) (shown (some f)))` and `(->shelf (some f) 1)`.
  - Both take the bare parameter, as in `(call-it f)`.
- **A closure parameter whose type holds a function and a borrow**, as in `(fn ((held (pair (fn () int) (ref str)))) (second held))`, because the emitted parameter names an `impl Fn` type, which Rust does not allow in a closure.
- **A closure that returns a closure, in a holder in the result of a `defn`**, as in `(defn kept () (some (fn () (fn () 2))))`, because the emitted result names a `fn` type that the inner closure does not take. The holder is also a positional constructor that keeps its type parameter, as in `(->crew (fn () (fn () 2)) (vec))` with `(defstruct (crew a) :lead a :others (vec a))`.

For a function that returns an iterator, the place is a loop binding or a `def`.

For a function that returns a closure, the place is also a parameter of a `defn`, the result of a `defn` or an argument of a positional constructor.

A **lending function** is a named function that borrows a parameter and whose result can hold a borrow. The result is one of these:

- a borrow, or a value that holds one, as in `(defn label-of (badge) (:label badge))`
- a closure that captures a borrowed parameter, as in `(defn sizer (badge) (fn () (:size badge)))`
- a closure, when the function also takes a function
- an iterator, as in `(defn raised (numbers) (map (iter numbers) (fn (number) (+ number 1))))`

A function that returns a closure without such a capture is not a lending function: `(defn size-now (badge) (let (size (:size badge)) (fn () size)))`. The compiler stores it in a closure that takes the parameter by value: `Some(|argument: Badge| size_now(&argument))`.

An enum payload, a branch or a block stores two kinds of function under their own signature, with no closure around them:

- a lending function, because the closure would own the parameter that the result borrows
- a function that changes a Copy parameter for its caller, because the closure would change a copy

rustc reports these cases of a function that is stored under its own signature:

- a call that passes the parameter by value, as in `((unwrap (some label-of)) badge)`
- a place whose type the compiler writes, such as a loop binding, a `def`, a parameter or the result of a `defn`, or an argument of a positional constructor: `(defn give () label-of)` fails, and so does `(defn give () raised!)` with `(defn raised! (n) (set! n (+ n 1)) n)`
- a function that borrows a parameter, takes a function and returns a closure, when nothing calls the stored value, because no call says which function it takes

A `let`, an argument or a `vec` of only bare names puts a lending function in a closure that owns the parameter. `knave` refuses it with `L0510` or `L0520`, except in a `def`, where rustc reports it. If the function returns an iterator that its type does not show to hold a borrow, as in `(let (reader raised) ...)`, rustc reports it.

rustc also reports a `let` of a generic function that borrows a parameter, when a call passes it a function and the result can hold that function: `(let (note noted) (note seven badge))` with `(defn noted (value badge) (println (:label badge)) value)`, when other calls make `value` generic.

A `let`, an argument or a field refuses with `L0507` a named function whose signature names a lifetime, such as `(type left-of (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))`. A branch and an enum payload take such a function.
