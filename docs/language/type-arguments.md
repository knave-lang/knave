# Type arguments

## When a call writes its type argument

- A call of a function whose type parameter appears only in the result, as in `(type port (where ((a number)) (fn () a)))`, emits its type argument where Rust cannot infer it.

  `(+ (port) (the u8 5))` emits `port::<u8>() + 5_u8`, because Rust picks an operator from the types of both operands.

- A call that Rust can settle writes no type argument, so `(take (port))` emits `take(port())`.
- A `let` that Rust settles from a later use writes none, so `(let (n (port)) (take n))` emits `let n = port();`.
- A type parameter that an argument fixes is written as `_`, as in `convert_to::<_, f64>(3_i64)`.
- Each of these places writes the type argument:

  - an operand of an operator or a comparison
  - a match scrutinee
  - an argument of a `rust` template whose text does not show where the type goes

- If a unary operator reads a `let` local before a later use settles the local, the call in the `let` writes the type argument. `(let (n (port)) (println (- n)) (take n))` emits `let n = port::<f64>();`.
- A read counts against a later use in the order in which Rust types the program:

  - Rust types the parts of an operator, a struct, a vector, a `match` and an `if` from left to right. The order is the order of the emitted Rust, not of the source.
  - Rust types the parts of a call from left to right, and the closures among the call's arguments last. A closure in any other place, such as a tuple of a `rust` template, keeps its place.
  - `(same (- n) (take n))` writes the type argument of `n`, because `(- n)` comes first. `(same (take n) (- n))` writes none.
  - Rust types an operator's left operand before its right operand. If only a number literal in the right operand settles the left one, the result stays open, so `(println (- (+ n (same n 2.5))))` writes the type argument of `n`. `(println (- (+ (same n 2.5) n)))` writes none.
  - A `set!` or a `push!` settles its place after Rust types the stored value, so `(set! n (same (- n) 2.5))` writes the type argument of `n`.
  - An `assoc` or an `update` of a struct that a place holds emits `Cell { held: .., ..c }`. Rust types the new fields first and `c` last, so `(held-of (assoc c :held (- (:held c))))` writes the type argument of the call that `c` holds.
  - An `assoc` or an `update` of any other struct value emits `let base = ..;` before the struct. Rust types the value first and the new fields after it, so `(assoc (cell-of (take n)) :held (- n))` writes none.
  - If a call or a template binds its arguments to `let` statements first, Rust types the bound arguments in the order of those statements. A template that writes `{1}` before `{0}`, or writes a placeholder twice, binds each argument in the order of the call.
  - An argument, a field or a branch that Rust types with no expected type meets the type of its place only when Rust has typed the whole of it. So `(println (if ready (take 1.5) (same n (- n))))` writes the type argument of `n`.
  - A read of a field, a method or an index of a local needs the type of the local at once. A type that a later part of the same expression gives comes too late. With `build` of type `(where ((a fresh)) (fn () a))`, `(let (c (build)) (set! (:held c) (held-of c)))` emits `let mut c = build::<Cell<f64>>();`.
  - A dereference of a reference that a call or a field lends does not need the type behind the reference. `(let (xs (ports) x (at xs 0)) (println (- (same x (do (println (measure xs)) 2.5)))))` writes no type argument for `(ports)`, because Rust types `(measure xs)` before it needs the type of `x`.

- A read marks only the calls whose type the read value takes. A call in an argument of a function whose declared result fixes the type is not marked, so `(let (n (port)) (println (- (take n))))` emits `let n = port();`.
- A value that becomes a trait object neither reads nor settles a call, because Rust defers the check of the trait. With `(type weigh (fn ((box shape)) int))`, a call stored in `n` writes no type argument for `(weigh (box n))` if a later use settles `n`.
- If a `let` holds a value of an open type, such as `(vec)`, `none` or `2.5`, a call stored in the local shares the local's type. A read of the local then reads the call. `(let (n (port) xs (vec)) (push! xs n) (println (- (at xs 0))) (take n))` emits `let n = port::<f64>();`.
- A number literal whose text shows no type, such as `2.5` for a `float`, does not settle a call. The same holds for a local, a field or another value that holds only such literals, because Rust gives such a literal an open type.

  - If `s` is computed from `n` before the literal reaches `n`, a later read of `s` that needs the type writes the type argument. `(let (n (port) s (+ n n)) (set! n 2.5) (println (- s)))` emits `let mut n = port::<f64>();`.
  - If a method of a `rust` template reads `n` after the literal, the call writes the type argument, as in `(set! n 2.5) (println (sqrt n))`.
  - Any other read of `n` after the literal writes none, so `(let (n (port)) (set! n 2.5) (println (- n)))` emits `let mut n = port();`.
  - A value of a known type settles the call, as in `(set! n (the float 2.5))`.

- If neither the place nor the stored value of a `set!` or a `push!` has a settled type, the write settles neither.
- If a `let` states a type that holds a function, as in `(the (vec (fn (int) int)) (empty))`, the `let` emits no annotation. The call then emits `empty::<fn(i64) -> i64>()`.
- If a later use stores a function in such a local, the call writes no type argument. A closure that captures has no type to write. If a `match` reads the local before the store, the call writes the type argument.
- A borrow that Rust coerces, as from `(vec float)` to `(ref (slice float))`, needs the type before the coercion, so `(total (keep (build)))` emits `total(&keep(build::<Vec<f64>>()))`.
- A `rust` template settles a type only where its text shows the type, even if the declared type of the template is concrete. With `blank` a template `Default::default()` of type `(fn () float)`, `(+ 1.5 (same (port) (blank)))` emits `1.5 + same(port::<f64>(), Default::default())`.

  - The result of a template takes its type from the arguments that its text passes through. With `product` a template `{0} * {1}` of type `(fn (float float) float)`, `(let (n (port) s (product n 1.5)) (println (- s)) (take n))` emits `let n = port::<f64>();`.
  - A `defn` settles its arguments, because its Rust signature states their types. So `(println (take (port)))` writes none, and `(println (keep (port)))`, with `keep` a template `{0}` of type `(fn (float) float)`, writes the type argument.

- A call through a value whose Rust type is open settles no argument. With `(let (f keep n (port)) (println (f n)) (println (- n)) (take n))` and `keep` a generic function, the `let` emits `let n = port::<f64>();`.
- A trait method settles its arguments of type `self` only if the type of its receiver is known. With `l` a `let` local that holds `2.5`, `(join l n)` settles no call that `n` holds.
- When the compiler cannot show that Rust settles the type, it writes the type argument.
