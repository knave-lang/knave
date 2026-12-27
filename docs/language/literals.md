# Literals

## How a literal takes its type

- An integer literal can become any number type, so `(->point 1 2)` emits `make_point(1.0, 2.0)`.
- A float literal can become `f32` or `float`.
- Every number pattern is checked against the range of its type, as a literal is: `(match (the u8 7) (300 "big") (_ "small"))` is an `L0406` at `300`.
- Every literal is checked against the range of its type. A float literal too large for its type, such as `1e400` or `(the f32 1e39)`, is an error, and one too small, such as `1e-400`, rounds to zero, as in Rust.
- A call pins a literal parameter the way it pins any inferred parameter, so a helper called once with a `usize` keeps `usize` in its parameter and its literals.
- A use pins a literal in a function's result the same way, so `(defn port () 8080)` passed only where a `u16` is expected emits `fn port() -> u16`.
- A pin passes through other unannotated functions.

  `(defn other () (port))` used only where a `u16` is expected pins both `other` and `port`, a wrapper `(defn wrap (y) (build y))` takes the `u16` that `build` gives `y`, and `(build-with ->car)` pins the `2025` that `(defn build-with (constructor) (constructor "Nissan" 2025))` passes to its function parameter.

  Two uses that want different types leave the literal open, and the default then fails at the first use that disagrees.

  A function that passes its own open parameter to a literal parameter, as `(defn foo (x) (bar x))` does, uses `bar` at each type that its own callers pass, and at no type if nothing calls it.

  When a function's parameters do not all agree, each literal parameter whose uses agree is still pinned, and the rest stay generic.

- A literal at a trait's second type takes its type from the trait's one row that fits the rest of the bound. With a row `(with (vec item) item)` and `bytes : (vec u8)`, a call whose bound pairs `bytes` with `3` makes `3` a `u8`, and `(pair 3 x)` and `(some 3)` take their parts' types the same way. When two rows fit, the literal waits for its default, and the bound is checked again.
- A literal whose type is still open after pinning defaults to `int` or `float`, Rust's `i64` or `f64`.

  The emitted literal carries a suffix (`3_i64`) wherever rustc would otherwise infer a different type.

  An argument at a type parameter is such a place: `(twice 3000000000)` emits `twice(3000000000_i64)` when `twice` is generic.

  So is the argument of a `{index? 0}` placeholder, unless it is a non-negative literal.

  A branch or a block in that place carries the suffix too.

  So does a payload, a field or a closure result.

  A literal keeps no suffix where a written type, another argument or the rustc default already fixes its type.

  So `(larger 1 odometer)` emits `larger(1, odometer)`.

- A block that binds a literal to a name and returns that name emits the literal alone. As an argument of a Rust template, the literal carries its type's suffix, so `(println (the u16 0))` emits `0_u16`. Elsewhere it carries a suffix only where a literal of that type would, so `(port-of (the u16 0))` emits `port_of(0)` when `port-of` takes a `u16`.
- A block that binds a call to a name of a written type and returns that name, as `the` does, emits the call alone when the call fixes its own Rust type.

  A call of a function does so when the function's written or inferred result type names no type parameter.

  A call of a `rust` template does so when the whole text of the clause that the call chooses is a call whose Rust result type is known.

  Such a call is one of these:

  - `format!`
  - a runtime function, when its turbofish writes each type parameter that its Rust result type names, and writes no pointer such as `&Vec<{a}>` or `Box<{a}>` there
  - a `collect`, `parse`, `product` or `sum` method whose turbofish leaves no part as `_`
  - a method with one result type, such as `len` or `to_string`, on `{0}`, on a string literal, on any runtime call or on another such call

  So `(the int (convert x))` emits `crate::rt::convert::<i64, _>(x, "int")` and `(the string (str "Leaf"))` emits `"Leaf".to_string()`.

  The block stays, as `{ let result: u8 = same(3); result }`, for each of these:

  - a generic callee such as `same : (where (a) (fn (a) a))`
  - any other template, because rustc never sees the type that the template declares, as in `(the string (owned "ab"))` for a template `{0}.into()`, or because the call leaves it to inference, as in the templates `crate::rt::convert({0}, {name to})` and `crate::rt::convert::<_, {a}>({0}, {name a})`
  - a callee that is a local, because Rust infers a local closure's result type from its body
  - a borrow that the written type changes, as `(ref (vec int))` to `(ref (slice int))`

  Where the call stands alone, its temporaries live to the end of the enclosing statement, as they do without `the`.

- Without a signature, a literal never makes a function generic: `(defn increment (x) (+ x 1))` has type `(fn (int) int)`.
- A signature's type parameter opts in. A literal can take the parameter's type if it fits every type the parameter's traits allow, which are the implementors those traits share:

  ```lisp
  (type increment (where ((n number)) (fn (n) n)))
  (defn increment (x) (+ x 1))        ; emits x + N::from_literal(1)

  (type halve (where ((n floating)) (fn (n) n)))
  (defn halve (x) (* x 0.5))          ; emits x * N::from_float_literal(0.5)
  ```

  `(+ x 300)` with `(n number)` is an error, because `n` can be `u8`. `(* x 0.5)` with `(n number)` is an error, because `n` can be an integer type. A literal whose parameter has no trait is an error, because the parameter can be any type. The conversion is exact for every allowed type, so Rust folds it into a constant.

- A number pattern on a value of a type parameter fits every type that the parameter's traits allow, as a literal does.

  Rust has no pattern of an open type, so the pattern emits a guard: `(match x (0 "zero") (_ "many"))` with `(a number)` emits `number if number == A::from_literal(0) => "zero"`.

- A string literal has type `(ref str)`.
