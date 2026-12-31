# Closure clashes

After every other check passes, `check` looks for clashes of a closure that rustc is sure to refuse. It looks only in the functions of the program's own modules that something calls.

When it is not sure, it reports nothing, and rustc checks the program. It reports nothing in a function that holds a call that may never return, such as `(exit 1)`, or a template that may skip an operand.

Nor does it report in a function that holds a value of a Rust type that the program declares with `deftype`, or a call into a crate other than Rust's own.

It also reports nothing in a function that holds one of these forms:

- a `let` or a `local` that binds a value to `_`, because Rust reads nothing in `let _ = total;` and drops a new value at once
- a `match` on anything but a literal, a `pair`, a struct or an enum value written there, or a call of a function written in Knave, because a `_` arm reads nothing of a place
- a `loop`, or a call of a closure written in place, because a `loop` may never end

A closure changes a place when a `set!` names the place, or when a call takes the place as `mut`. The call must be of a function written in Knave, of a prelude function such as `push!`, or of a template that writes `&mut` before the place.

A template of the program such as `{0}.len()` may only read its `mut` parameter, so rustc checks a closure that calls it.

## What `check` reports

`check` reports these clashes:

- In a call of a function and in a `pair`, when one argument is a written closure that changes a place, a later argument cannot use that place, `L0518`. `(two (fn () (push! m 1) 1) (fn () (len m)))` is an error.
- A closure that returns a captured local takes its value when the closure is made. A named closure that was made before then and borrows the local cannot be used later in the same block, `L0519`. A closure made after a `set!` gives the local a new value borrows the new value, so its use is no error.
- A local holds a closure that a function returned, such as `(same (fn () a))`, until its block ends. A tail call cannot give the borrowed parameter `a` a new value before then, `L0518`.
- An argument written as a block cannot give a closure that borrows a local of the block, `L0510`.

`docs/language/closure-kinds.md` holds the rule for a closure that passes a function parameter on.

## What is left to rustc

rustc still reports these clashes:

- one in a function that holds a form named above
- one inside the body of another closure, or beside a template that is not a call of a function or a `pair`
- one of a closure that a branch, a `match`, a struct or a call of a trait method gives, or a call of a function inside an argument
- a move that a closure makes other than by returning a whole local, as `(fn () (eat text))` and `(fn () (:name user))` do
- a move of a value that a named closure borrows, or a second call of a named closure, when a `set!` in the function gives that name another closure
- a `set!` or a move of a value that a returned closure still borrows, except in a tail call
- a tail call that comes after another use of the local that holds the returned closure
- a use of a place between two calls of a named closure that changes it, in one expression
- a block outside an argument whose closure borrows a local of the block
- one that involves a value whose type holds a function or a borrow
