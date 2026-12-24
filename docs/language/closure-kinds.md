# Closure kinds

## A closure's kind

A closure's body decides its kind.

A closure that moves a capture or a field of one, calls a captured `FnOnce` closure, or passes a capture to a parameter that owns it, unless its template borrows it, is `FnOnce`.

A struct update moves its base's fields by the rule under [Fields](moves-and-updates.md#fields), so a closure that updates a capture moves it only when the update leaves out a field that is not Copy: with `(defstruct garage :name string :city string :size u16)` bound to `g`, `(fn () (assoc g :name (str "x") :city (str "York")))` stays `Fn`, because `size`, the only unlisted field, is Copy.

Calling a local `FnOnce` closure moves it, so a second call is a use-after-move error, `L0501`.

One that changes a capture, calls a captured `FnMut` closure, or passes a capture to a `mut` parameter, is `FnMut`.

Every other closure is `Fn`.

A closure that another closure returns takes its kind from its own body by the same rules. A call of the outer closure gives a closure of that kind, through any number of calls and `local` aliases.

With `(let (make-getter (fn () (fn () (keep model)))) ...)`, `(twice (make-getter))` is `L0509` as passing the inner closure directly is, and a second call of `getter` in `(let (getter (make-getter)) ...)` is `L0501`.

A call of a function whose signature writes its result's kind gives a closure of the written kind, whatever kind the body returns: with `(type make (fn () (fn-once () string)))`, a second call of `getter` in `(let (getter (make)) ...)` is `L0501`.

A function parameter takes the weakest kind every use allows: a call that is its only use allows `FnOnce`, any other call needs `FnMut`, and a pass needs its callee's kind.

A call inside a local closure bound with `local` counts once for each use of that closure, so a closure called twice, or passed where a `FnMut` is expected, makes the parameter `FnMut`.

A call or a pass through a `local` alias of a parameter or of a local closure is a use of what it aliases, so two calls of `again` in `(let (again step) ...)` call `step` twice.

A call inside a lambda passed where a `FnMut` is expected, such as the callback of `for-each`, can run many times, so it makes the parameter `FnMut`.

Uses in different branches of an `if` or a `match` are not counted together, and a pass that can come back to the same parameter through recursive calls allows every kind.

A pass moves the parameter, so it must be the last use.

A call of a `FnMut` binding whose argument mentions the same binding binds that argument and every argument before it with `let` before the call, because Rust borrows the callee mutably before it evaluates the arguments.

A signature writes `(fn-mut ...)` or `(fn-once ...)` to pin a kind, and that written kind is exact; a plain `(fn ...)` leaves the kind to inference.

The prelude's `rust` templates write the kind their Rust body requires.

`Fn` meets `FnMut` and `FnOnce`, and `FnMut` meets `FnOnce`, as in Rust.

A closure stronger than the parameter accepts is an error, `L0509`; its label names the capture and its help says to clone it or to borrow it.
