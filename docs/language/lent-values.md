# Lent values

## The help for a value passed to a function value

A parameter passed to a function value is owned, as [Parameter modes](parameter-modes.md#modes) says. The examples below use `(defn twice (f x) (f x) (f x))`.

A second use of `x` is one `L0501`. Its help writes the type of `x` as a borrow only if that edit works: the compiler checks a copy of the program with the edit, which has to remove the error and add none. In every other case the help is the usual `clone`.

The compiler tries the edits in this order and gives the first one that works:

1. `(x (ref _))`
2. `(x (mut _))` together with the type of the function value, `(f (fn-mut ((mut _)) _))`. The keyword is `fn-once` when the body calls `f` once.

It tries an edit only where all of these hold:

- The user wrote the function and the parameter in a module of the project, not of a library, and the parameter has no written type. The same holds for `f` in the second edit.
- No macro of the program receives the written name of the parameter, or of `f` in the second edit, and no other form of the expanded program comes from that name, so the checked copy is the program that the edit gives.
- Each use that owns `x` passes it to a function value, or to a definition whose parameter is itself passed on that way. In the second case the edit is to the definition's parameter.

It tries no edit for an error that the edits already suggested fix. Two suggested edits never write the type of the same parameter, and each further edit has to work together with those already suggested. An edit that does not gives way to `clone`.

Each edit is suggested once, at the second use of `x` if there is one, and otherwise at the first move of a caller's value into `x`.

The suggested edits together can fix other errors. Such an error is not reported if it proposed an edit too, or if it is about a parameter of a function that a suggested edit changes. So one edit of `x` is the only help for `(defn both (f x y) (f x) (f y) (f x) (f y))` where it also fixes `y`.

A `(mut xs)` passed to a parameter that is owned only because the body passes it on to such an `x` is an `L0506` with the same help, and only when no `L0501` gives that help.

rustc is not part of the check. It can still refuse the edited program where a `def` holds a function that borrows its parameter (rm-e38b), where a branch chooses the function value (rm-afab), or where a recursion swaps two function parameters (rm-31bf).
