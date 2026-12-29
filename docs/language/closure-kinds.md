# Closure kinds

## A closure's kind

A closure's body decides its kind.

A closure that moves a capture or a field of one, calls a captured `FnOnce` closure, or passes a capture to a parameter that owns it, unless its template borrows it, is `FnOnce`.

A capture that is the value of a block, an `if`, a `match` or a `loop` moves out of its place, even when a call only borrows that value, so `(fn () (len (do name)))` is `FnOnce` unless `name` is Copy. A `mut` reference that such a form passes to a call stays in place, because Rust reborrows it.

A struct update moves its base's fields by the rule under [Fields](moves-and-updates.md#fields), so a closure that updates a capture moves it only when the update leaves out a field that is not Copy: with `(defstruct garage :name string :city string :size u16)` bound to `g`, `(fn () (assoc g :name (str "x") :city (str "York")))` stays `Fn`, because `size`, the only unlisted field, is Copy.

A `match` on a capture moves it only when a pattern takes a part.

A pattern takes each part that it binds and that is not Copy.

It also takes each owned text that it compares with a literal and each part in a `Box` that it looks inside, except in a type with a destructor.

With `(defstruct car :year int :name string)` bound to `c`, `(fn () (match c ((car :year y) y)))` is `Fn`, and `(fn () (match c ((car :name n) n)))` is `FnOnce`.

When the capture's type is a type parameter, the type that every call gives the function decides: with `(defn twice (n) (match (some (fn () n)) ((some g) (len (vec (g) (g)))) (none 0)))`, the closure is `Fn` when the only call is `(twice 4)`.

A function that is called at several types stays generic. Its closure is `FnOnce` there unless the parameter has a `copy` bound, written or inferred.

With `(defn show (n) (match (some (fn () n)) ((some g) (println (g)) (println (g))) (none (println n))))`, the last read of `n` infers the bound.

An error that rests on a parameter with an inferred bound waits until the bound is applied. Every other error of the program is reported at once.

Calling a local `FnOnce` closure moves it, so a second call is a use-after-move error, `L0501`.

One that changes a capture, calls a captured `FnMut` closure, or passes a capture to a `mut` parameter, is `FnMut`.

A closure that passes a captured closure by name to a closure that a `let` or a `local` binds lends it when the parameter emits as a borrowed trait object.

That pass makes the outer closure `FnMut` when the parameter is `&mut dyn FnMut`, and leaves it `Fn` when the parameter is `&dyn Fn`.

Every other closure is `Fn`.

A closure that another closure returns takes its kind from its own body by the same rules. A call of the outer closure gives a closure of that kind, through any number of calls and `local` aliases.

With `(let (make-getter (fn () (fn () (keep model)))) ...)`, `(twice (make-getter))` is `L0509` as passing the inner closure directly is, and a second call of `getter` in `(let (getter (make-getter)) ...)` is `L0501`.

A call of a function whose signature writes its result's kind gives a closure of the written kind, whatever kind the body returns: with `(type make (fn () (fn-once () string)))`, a second call of `getter` in `(let (getter (make)) ...)` is `L0501`.

A function parameter takes the weakest kind every use allows: a call that is its only use allows `FnOnce`, any other call needs `FnMut`, and a pass needs its callee's kind.

A call inside a local closure bound with `local` counts once for each use of that closure, so a closure called twice, or passed where a `FnMut` is expected, makes the parameter `FnMut`.

A call or a pass through a `local` alias of a parameter or of a local closure is a use of what it aliases, so two calls of `again` in `(let (again step) ...)` call `step` twice.

A call inside a lambda passed where a `FnMut` is expected, such as the callback of `for-each`, can run many times, so it makes the parameter `FnMut`.

A call inside a lambda passed where an `Fn` is expected, such as to a trait method that takes a `(fn () int)`, makes the parameter `Fn`.

Uses in different branches of an `if` or a `match` are not counted together, and a pass to a parameter of a top-level function that can come back to the same parameter through recursive calls allows every kind.

A closure that calls or passes a parameter, and that such a recursion passes on, limits the parameter only to the strongest kind that the uses of every parameter of the recursion allow.

When the recursion passes a parameter on through closures bound by `local`, the parameter takes the strongest kind that a call passes, up to the same limit.

So `walk` accepts a closure that changes a capture in `(defn walk (n step) (let (go (fn (f) (if (> n 0) (walk (- n 1) f) (f)))) (go (fn () (step)))))`.

A pass moves the parameter, so it must be the last use.

A call of a `FnMut` binding whose argument mentions the same binding binds that argument and every argument before it with `let` before the call, because Rust borrows the callee mutably before it evaluates the arguments.

A signature writes `(fn-mut ...)` or `(fn-once ...)` to pin a kind, and that written kind is exact; a plain `(fn ...)` leaves the kind to inference.

The prelude's `rust` templates write the kind their Rust body requires.

`Fn` meets `FnMut` and `FnOnce`, and `FnMut` meets `FnOnce`, as in Rust.

A closure stronger than the parameter accepts is an error, `L0509`; its label names the capture and its help says to clone it or to borrow it.

## A parameter that a function keeps

A parameter of a top-level function that nothing calls takes the strongest kind that a call passes to it, whether the body returns it, stores it, passes it on or ignores it, so `(defn ignore (action) 1)` accepts any closure.

This rule covers neither a parameter of a closure bound by `local` nor one of a trait method: a pass of such a parameter to a function that never calls it, or to a template that stores it, makes the parameter `Fn`.

A parameter of a closure bound by `local` that is only stored or chosen, such as in `(some action)` or `(if c action other)`, is `Fn`, also inside a callback that is called more than once.

A call of such a parameter through a `let` alias counts as a call of the parameter only inside a top-level function that has a parameter of function type.

A `rust` template whose parameter is a type parameter, such as `vec`, `pair` or `push!`, stores the closure and does not call it.

A pass to a parameter that this rule covers, or to such a template, allows every kind.

The same rule covers a parameter of a top-level function that the function calls and also stores, returns or passes to something that never calls it, up to the limit that the function's own uses set.

The limit is `FnMut` when the parameter is called and then kept, and `FnOnce` when one branch calls it and another keeps it.

So `(defn both (action) (println (action)) (ignore action))` accepts a closure that changes a capture, and its parameter is `Fn` when every call passes an `Fn` closure.

When the argument is itself a parameter, its kind follows from its own callers.

A closure that passes a captured function parameter to a call, or a captured name that a `let` or a `local` binds to a closure that a program function returned, moves it and is `FnOnce`, because Rust does not copy an `impl Fn` value: with `(defn call2 (f) (+ (f) (f)))`, the closure in `(defn in-place (q) (fn () (call2 q)))` is `FnOnce`.

Such a name moves only where the emitted Rust moves it:

- as an argument that a parameter takes by value
- as a returned or stored value
- as the value of a `let` or a `local` with a name
- as a statement
- as an operand that the text of a template moves

A template that calls the name, borrows it or does not write it leaves it in place, and so does a binding of `_`.

With `(def app (rust "{0}()" (fn ((fn () int)) int)))`, the closure `(fn () (app held))` can run twice.

The name can take the returned closure as the value of a block or a `loop`, whatever names it has inside: with `(defn same (f) f)`, `(fn () (call2 held))` is `FnOnce` after `(local held (let (k (same (fn () n))) k))`.

The compiler does not know a closure that a trait method returned, or one that a name bound to a block that gives a function returned, as `mk` in `(let (mk (do same)) (mk (fn () 2)))`. rustc reports a second use of such a closure.

A closure that passes, stores or rebinds a captured closure that a `let` or a `local` binds follows the captures of that closure.

When the captured closure takes a value that is not Copy, directly or through another closure that it takes, it moves, so the outer closure is `FnOnce`. When every value that it takes is Copy, Rust copies it, and the outer closure keeps its kind.

With `(let (s (str "ada") c (fn () (len s))) (fn () (call-once c)))`, the returned closure can be called once: a second call is `L0501`, and a pass to a parameter that calls it twice is `L0509`.

A closure that moves such a parameter out of its captures, as `(fn () (len (vec action)))` does, is `FnOnce`, unless the parameter is emitted as a `fn` pointer, which is Copy.

A borrow such as `(ref action)` is not counted as a use.

## A closure in a value

A value that holds a closure has the kind of the parameter or the closure that was put into it, never the kind of another closure of the same type: with `(defn first-of (a b) (let (gone b) (some a)))`, the kind of `b` does not reach the result.

A call of a function that is generic over the parameter gives a closure of the kind that this call passes: with `(defn same (action) action)` that a program also calls with an `int`, `(same (fn () name))` is an `FnOnce` closure.

If the function is not generic over the parameter, its one Rust signature serves every call, so its result has the strongest kind of all calls.

A closure that a pattern or a `let` takes out of a value keeps its kind, so an `FnMut` binder emits as `mut`, and a second call of an `FnOnce` binder is `L0501`.

`try` counts as taking the closure out.

The value that an `assoc` returns has the kinds of the closures in its base and of the closure in its item.

A `set!` does not give the holder the kind of the closure in its new value, so rustc reports the call of a changing closure that a pattern takes out after it.

A binder that a pattern takes out of the result of a call of a closure bound by `local` does not keep the kind: rustc reports the call of a changing closure there, and the second call of a moving one.

## The written type of a value that holds a closure

Where a `let` writes the type of a value that holds a closure, as Rust needs for the `int` beside it, each closure gets its own type.

A closure that captures takes `_`: `(local both (pair (fn () (len n)) 2))` emits `let both: (_, i64)`.

In such a type, a named function and a closure that captures nothing take their `fn` type when the `let` puts them into a new holder, also when they come out of another holder or a call, so `(let (slot (pair (first both) 0)) ...)` accepts a second function through `set!` when `(first both)` captures nothing.

A holder that is taken whole out of another holder keeps the closure's own type and takes `_`, as in `(let (inner (first outer)) ((first inner)))`.

So does a borrow, as in `(pair (ref held) 1)`, because Rust does not turn a borrowed closure into a borrowed `fn`.

The `_` rule does not cover the result of a closure bound by `local`: `(local both (pair (wrap 1) 2))` with `(local wrap (fn (k) (fn () (+ k n))))` writes the `fn` type, and rustc reports it.
