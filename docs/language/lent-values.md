# Lent values

## The help for a value passed to a function value

A parameter passed to a function value is owned, as [Parameter modes](parameter-modes.md#modes) says. The examples below use `(defn twice (f x) (f x) (f x))`.

When every function given for `f` takes only a borrow, a second use of `x` is one `L0501`, whose help writes the type, as `(x (ref _))`, or as `(f (fn-mut ((mut _)) _))` and `(x (mut _))` when `twice` or a function given for `f` changes the value. The function keyword is `fn-once` when the body calls `f` once.

The `(mut _)` help appears only when that edit alone type-checks. Otherwise the help is the usual `clone`, as when a caller passes `x` a new value such as `(vec 1)`, one call passes the value twice, or `twice` also passes `x` to a definition whose parameter has no written type.

A closure bound to a name, as in `(local add (fn (v) (push! v 1)))`, takes `v` by value in its type, so `(twice add xs)` also gets the `clone` help. A closure written in the call, or one whose parameter is written `(v (mut _))`, keeps the `(mut _)` help.

Neither the `(ref _)` nor the `(mut _)` help appears when a function returns a closure that captures `x`, as `(defn later (f x) (fn () (f x) (f x)))` does, because the closure can outlive the borrow. The help is then the usual `clone`. The same holds when a caller returns a closure that captures the parameter it passes as `x`.

The `clone` help also stays when `twice` is used other than as the callee of a direct call, such as in a `local`, a `def`, an argument, a field or a branch, because a written borrow changes the type of `twice` there.

The same holds for a function that passes its own parameter on as `x` or as `f`.

The moves of a caller's value into such an `x` report nothing beside that error. If `x` itself has no second use, the first of them reports it, with the same help.

A `(mut xs)` passed to a parameter that is owned only because the body passes it on to such an `x` is an `L0506` with the same help, and only when no `L0501` gives that help.
