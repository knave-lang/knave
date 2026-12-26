# Definition values

## A value that needs itself

A `def` whose value reads the `def` itself, directly or through the values of other definitions, is `L0481`, as `(def total (+ total 1))` is.

A read in the body of a `loop`, or of a function that the value writes and calls on the spot, counts. A read in any other function's body does not, because the function runs later: a function may call itself, and `(def steps (vec count-steps))` may sit beside a `count-steps` that reads `steps`.

The compiler does not follow a call from the value into a function that reads the `def`. That program never finishes: it waits for the value without end when it first needs it.

## Integer arithmetic

The compiler computes the integer arithmetic of each `def` that is not a function: `+`, `-`, `*`, `/` and `rem` over literals and over other such definitions.

A result that does not fit its type and a division by zero are `L0480` at the operation, whether or not the program reads the `def`.

Only an operation that the value always runs counts, so a branch of an `if` or a closure reports nothing.

A `rust` template's value and a function's result are unknown, so arithmetic over them reports nothing.
