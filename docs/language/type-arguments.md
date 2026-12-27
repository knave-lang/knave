# Type arguments

## When a call writes its type argument

- A call of a function whose type parameter appears only in the result, as in `(type port (where ((a number)) (fn () a)))`, writes the type argument unless the place of the call states its type or Rust cannot name the type.

  `(let (n (port)) (println (take n)))` emits `let n = port::<f64>();`, because the `let` states no type. What later code does with `n` does not count: Rust types the program in an order that a reader does not see.

- `(take (port))` emits `take(port())`, because the parameter of `take` is a `float`.
- Each of these places states its type, if the type that the Rust there declares names no type parameter:

  - an argument of a `defn`, called by its name
  - an argument of a closure, called in place or through its local, and of a function that a parameter holds
  - a field of a struct or a part of an enum variant, when the value is built or updated
  - the value of a `let` that emits a type, and a value that `set!` stores in such a local or in a field
  - the result of a function, in each branch that gives the result
  - a value that `recur` gives, and the test of an `if`

- Every other place states no type. Examples are an operand, a match scrutinee, an argument of a `rust` template, an argument whose declared type is a type parameter, as in `(some (port))`, and the owner of a field that is read.
- A type parameter that an argument fixes is written as `_`, as in `convert_to::<_, f64>(3_i64)`.
- A borrow that Rust coerces, as from `(vec float)` to `(ref (slice float))`, states the type only inside the collection. So `(total (ports))` emits `total(&ports())`, and `(total (built))`, with `built` of type `(where ((a fresh)) (fn () a))`, emits `total(&built::<Vec<f64>>())`.

## Types that hold a function

- A closure that captures has no type that Rust can name, so a type argument that holds a function is left to Rust. `(let (v (empty)) (push! v (fn (x) (+ x step))))` emits `let mut v = empty();`.
- The call writes the function as a pointer, as in `empty::<fn(i64) -> i64>()`, where no closure can reach the type:

  - in a `match` scrutinee
  - in a `let` that states the type, as in `(the (vec (fn (int) int)) (empty))`, if no later line of the block stores a closure in the local
  - in a function whose result holds a function, if neither its body nor its parameters give a function value
