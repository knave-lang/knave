# Definition values

## A value that needs itself

A `def` whose value reads the `def` itself, directly or through the values of other definitions, is `L0481`, as `(def total (+ total 1))` is.

A read in the body of a `loop`, or of a function that the value writes and calls on the spot, counts. A read in any other function's body does not, because the function runs later: a function may call itself, and `(def steps (vec count-steps))` may sit beside a `count-steps` that reads `steps`.

A read in a branch of an `if`, in an arm of a `match` or in an argument of a `rust` template counts, even where the program never runs it. A read in the operand of `infer` does not, because the operand never runs.

The compiler does not follow a call from the value into a function that reads the `def`. That program never finishes: it waits for the value without end when it first needs it.

## Integer arithmetic

The compiler computes the integer arithmetic of each `def` that is not a function: `+`, `-`, `*`, `/` and `rem` over literals and over other such definitions.

A result that does not fit its type and a division by zero are `L0480` at the operation, whether or not the program reads the `def`.

Only an operation that the value always runs counts:

- The start values and the first pass of a `loop` count. A later pass does not.
- The body of a function that the value writes and calls on the spot counts. The body of any other function does not.
- The test of an `if` and the value of a `match` count. A branch of an `if` and an arm of a `match` do not.
- An operation after a `try` in the same function does not count, because the `try` may leave the function first. The same holds after a branch, an arm or an argument that holds a `try` and may be skipped, and after a `rust` template that may return or that Knave cannot read.
- A call that ends the program, such as `(exit 0)`, does not stop the operations after it from counting, because the compiler does not know that the call never returns.
- The operand of `infer` does not count.
- If a part of an `assoc` or a `set!` holds a `try`, no part of that form counts.

A `the` or a `do` around one value has that value. A function whose body is one value has that value where the `def` writes and calls it on the spot.

An argument of a `rust` template counts when the template always runs it. In a template that may leave the function early, no argument counts, wherever the argument stands. Knave assumes that a template may leave early in each of these cases:

- Knave cannot read the template.
- The template calls a Rust macro that Knave does not know. Knave knows `vec!`, `format!`, `print!` and `write!` and their variants, and the macros that stand for a literal, such as `stringify!`.
- Knave cannot read the arguments of a `vec!` or of another macro that evaluates its arguments, as in `vec![{0}; 2]`.

A `rust` template's value, the result of a function called by name, a `let` binding, a parameter, a `loop` variable, a field and a name that a pattern binds are unknown, so arithmetic over them reports nothing.
