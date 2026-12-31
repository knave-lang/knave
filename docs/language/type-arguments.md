# Type arguments

## When a call writes its type argument

- A call of a function whose type parameter appears only in the result, as in `(type port (where ((a number)) (fn () a)))`, writes the type argument unless the place of the call states its type or Rust cannot name the type.

  `(let (n (port)) (println (take n)))` emits `let n = port::<f64>();`, because the `let` states no type. What later code does with `n` does not count: Rust types the program in an order that a reader does not see.

- A call also writes the type argument of a number type that its arguments hold only inside a larger type, if none of them states the type. With `(defn default-of (choice) (unwrap-or choice 7))` called with an `int` and a `float`, `(println (default-of none))` emits `default_of::<i64>(None)`.

  So `(println (default-of (if ready (some 3) none)))` emits `default_of::<i64>(if ready { Some(3) } else { None })`.

  An argument states the type if Rust can read it from the argument alone, or from a local that the argument names. `none` and `(->box :v none)` state none. A number literal states the type if it carries a suffix or if its type is Rust's default.

  A closure and a call of a closure state what the body returns, so `(lazily (fn () none))` emits `lazily::<i64>(|| None)`.

  A local whose `let` emits no type states what its value states: `(let (f (fn () none)) (println (lazily f)))` emits `lazily::<i64>(f)`.

- A function value writes the type argument of each type parameter that the function has because of a number literal, unless something at the value states that type. `knave check` gives such a value the default type of the literal, and Rust does not know that default.

  With `(defn step (x) (+ x 1))` called with an `int` and a `float`, `(vec step)` emits `vec![step::<i64>]`, and `(let (g step) (g 2))` emits `let g = step::<i64>;`.

  Two things state the type:

  - the place of the value, as the list of places below says
  - another argument of the call that takes the value

  So the `step` in `(reduce (map (range 0 3) step) 0 +)` writes none, because the type of the range is known.

  A type parameter that is there for another reason, such as one with a written type, writes no type argument in a function value, unless it appears only in the result.

- `(take (port))` emits `take(port())`, because the parameter of `take` is a `float`.
- Each of these places states its type, if the type that the Rust there declares names no type parameter:

  - an argument of a `defn`, called by its name
  - an argument of a closure, called in place or through its local, and of a function that a parameter holds
  - a field of a struct or a part of an enum variant, when the value is built or updated
  - the value of a `let` that emits a type, and a value that `set!` stores in such a local or in a field
  - the result of a function, in each branch that gives the result
  - a value that `recur` gives, and the test of an `if`

- A closure states no type for its parameters if one of them is a borrow of a boxed trait object, as `(ref (box shape))` is, because the emitted closure then writes no parameter types. This holds for an argument of the closure, a value that `set!` or `recur` stores in a parameter, and an argument of a function that a parameter holds:

  ```lisp
  (let (b (box (->sq 1.5))
        f (fn ((s (ref (box shape))) (x float)) (println (area-of s) x)))
    (f (ref b) (port)))
  ```

  The call emits `f(&b, port::<f64>())`. A closure called in place emits its parameters as `let`s with a type, so there the call stays `port()`, unless the closure holds a `try`.
- A closure parameter or a `let` whose type is or holds an opaque type, as `(iterator float)` is, states no type, because Rust cannot name that type there. The parameter of a `defn` states it.
- Every other place states no type. Examples are an operand, a match scrutinee, an argument of a `rust` template, an argument whose declared type is a type parameter, as in `(some (port))`, and the owner of a field that is read.
- A type parameter that an argument fixes is written as `_`, as in `convert_to::<_, f64>(3_i64)`.
- A borrow that Rust coerces, as from `(vec float)` to `(ref (slice float))`, states the type only inside the collection. So `(total (ports))` emits `total(&ports())`, and `(total (built))`, with `built` of type `(where ((a fresh)) (fn () a))`, emits `total(&built::<Vec<f64>>())`.

## Types that hold a function

- A closure that captures has no type that Rust can name, so a type argument that holds a function is left to Rust. `(let (v (empty)) (push! v (fn (x) (+ x step))))` emits `let mut v = empty();`.
- The call writes the function as a pointer, as in `empty::<fn(i64) -> i64>()`, where the compiler can tell that no closure reaches the type:

  - in a function that has no parameter that holds a function and whose body gives no function value
  - in a `let` that states the type, as in `(the (vec (fn (int) int)) (empty))`, if each later line of the block only reads the local
  - in a `match` scrutinee, if each arm only reads the names that it binds to a function

- A line only reads a local if it calls the local, matches on it, or passes it to a call whose result holds no function and whose other arguments can hold no closure.
- Everywhere else the call writes no type argument. If later code then fixes no type either, rustc reports the missing type with E0282. An example is an alias of the empty list beside a closure that the list never holds:

  ```lisp
  (let (v (the (vec (fn (int) int)) (empty))
        w v
        add (fn (x) (+ x (the int step))))
    (println (add 1) (len w)))
  ```
