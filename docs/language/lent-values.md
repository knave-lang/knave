# Lent values

## The help for a value passed to a function value

A parameter passed to a function value is owned, as [Parameter modes](parameter-modes.md#modes) says. The examples below use `(defn twice (f x) (f x) (f x))`.

A second use of `x` is one `L0501`. Its help writes the type of `x` as a borrow when each of these holds:

- Each function given for `f` is a `defn`, or a closure written in the call or bound to a local. Its parameter takes only a borrow, and any type written on a closure's parameter is that borrow.
- Each parameter that holds the function, in `twice`, in a function that passes `f` on to `twice` and in a function that `twice` passes `f` to, has no written type, or has one that takes that borrow.
- `f` is only called or passed to a `defn`, and each such call gives it `x` itself. A call with another value, such as `(f (vec 1))`, `(f (clone x))` or `(f y)`, keeps the `clone` help, also in a function that `twice` passes `f` to.
- No function returns a closure that captures `x`, as `(defn later (f x) (fn () (f x) (f x)))` does, because the closure can outlive the borrow. The same holds for a caller that captures the parameter it passes as `x`.
- `twice` is used only as the callee of a direct call. In a `local`, a `def`, an argument, a field or a branch, a written borrow changes the type of `twice` there. The same holds for a function that passes its own parameter on as `x` or as `f`.

In every other case the help is the usual `clone`.

The help writes `(x (ref _))`, or `(f (fn-mut ((mut _)) _))` and `(x (mut _))` when `twice` or a function given for `f` changes the value.

The function keyword is `fn-once` when the body calls `f` once.

The `(mut _)` help has more conditions. The help stays `clone` in each of these cases:

- A caller passes `x` a new value such as `(vec 1)`.
- One call passes the value twice.
- `twice` also passes `x` to a definition whose parameter has no written type.
- A function given for `f` is a closure bound to a name, as in `(local add (fn (v) (push! v 1)))`, because it takes `v` by value in its type. A parameter written `(v (mut _))` lifts this case.

The moves of a caller's value into such an `x` report nothing beside that error. If `x` itself has no second use, the first of them reports it, with the same help.

A `(mut xs)` passed to a parameter that is owned only because the body passes it on to such an `x` is an `L0506` with the same help, and only when no `L0501` gives that help.
