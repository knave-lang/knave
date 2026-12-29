# Lints of a body

[Lints](lints.md) lists the code, the name and the label of each lint.

## `unused-value`

`L0818`: The bodies are those of a `do`, a `fn` and a `match` arm. The last form of a `do` or a `let` whose own value is dropped counts too.

`L0818`: It reports a literal, a name, a `quote` in macro code, a `fn`, an `infer`, a field read, a new struct by field name, a case of an enum, a `ref`, a `mut`, a `deref`, an `assoc`, each `map-at` read, and a call of an operator or of a function that only builds a struct.

`L0818`: An operator is a function whose `rust` template only applies Rust's operators, such as `+`, `=` or `not`. A function only builds a struct if its whole body is one new struct with a variable in each field, such as the constructor that `(->point 1 2)` calls.

`L0818`: Each part of the form must only compute a value too, so `(+ (next! numbers) 1)` is left out.

`L0818`: A call of any other function is left out, because the function can change an argument, print or stop the program. An operator that can stop the program, such as `/`, still counts.

`L0818`: If the program implements the Rust trait of an operator in the template, such as `std::cmp::PartialOrd` for `<`, a call of the operator is left out, whatever the types of its arguments, because it can run that `impl`.

`L0818`: In a program that implements `destructor`, a name, a `fn`, a field read, a new struct, a call of a function that only builds a struct, a case of an enum, an `assoc`, and `first` and `second` of a pair are left out, because a drop of their value can run code. So is an operator whose template can move an argument out, such as `*{0}` or `({0}, 1).1 == 1`.

`L0818`: An `if` and a `match` are left out, because their branches must agree on a type.

`L0818`: A value that a macro wrote together with the body around it is left out. A written value that a macro places in the program counts when each of its copies is dropped, as in `(ignore (+ 1 2))` with a macro `ignore` that expands to `(do (+ 1 2) (do))`.

## `loop-without-recur`

`L0819`: A `recur` inside a `fn` or another `loop` of the body repeats that one, so it does not count.

`L0819`: A `loop` that a macro outside the prelude wrote is left out.
