# Closure captures

## Closures that a function returns

A closure that reaches the result of a function or of a closure is a `move` closure, except in each of these cases:

- It changes a capture from outside that function or closure, directly or through another closure.
- It reads a capture from outside that function or closure that is not Copy, directly or through another closure.
- It changes a local of its returning closure that the returning closure reads after the closure is made. The change and the read can each be direct or through another closure.

In these cases the closure borrows its captures, because a copy would leave the outer local unchanged or moved, or would hide the change from the later read.

In `(fn (x) (fn (y) (+ x y bonus)))`, the inner closure is `move`, and copies `bonus` when it is made.

A closure that a function returns, or that its returned closure calls, takes each capture that is not Copy when it is made, so no later use can read that capture.

It takes only what it uses: a field read takes that field, `assoc` takes the fields it does not list, and a `match` that only binds Copy fields of a struct takes nothing.

No part can move out of a value whose type has a destructor, so a closure that would take a part of such a value takes the whole value, and one that uses only its Copy parts takes nothing.

A `match` on a field takes the whole field unless the field is Copy.

A value that a program function returned and that holds an `impl Fn` is not Copy, even when the closure's own captures are.

So a closure that takes such a value, or the part of it that holds the closure, is not Copy, and its second use is `L0501`.

With `(defn counted (f) (pair f 1))` and `(local a (counted (fn () (len v))))`, a returned `(fn () ((first a)))` can be used once.

A part whose type is a type parameter is Copy when the parameter is, by a written or an inferred bound, or when every call gives the function the same Copy type.

A `match` takes each part that it tests against a literal or against one variant of several.

The parts of a pair, a struct or an enum with one variant count one by one, so a closure that tests the first part of a pair leaves the second part, and a later `match` in the same body reads only the parts that its patterns test or bind.

A `set!` of a field that a closure took gives the field a new value, so a later use can read it.

A pass of a closure to a closure that a `let` or a `local` binds lends it, and so does a pass to a `rust` template that calls the closure or borrows it.

A template that passes the closure on to another function or method takes it.

A helper is a closure that a `let` or a `local` binds and that a returned closure calls.

The binding may write the closure's type with `the`, or make the closure at the end of a `do` that binds nothing.

When a helper shares a capture that is not Copy with a later use or with another returned closure, and every call of the helper sits inside one closure, the compiler moves the helper to the start of that closure. One closure then owns the capture, and its helpers borrow it.

In `(let (name (str x) size (fn () (len name)) twice (fn () (* 2 (len name)))) (fn () (+ (size) (twice))))`, the emitted `move` closure starts with `let size = || crate::rt::length(name.len());` and `let twice = ...`.

The forms of a `do` before the closure stay where they are written.

A helper stays where it is written when it is called outside that closure, passed as a value, moves a capture out, changes a capture, calls a captured function that is `FnMut` or `FnOnce`, or captures a local that a returned closure or a later form changes, whether that form changes the local itself or names a value that can hold a closure or a `mut` borrow that changes it.

A helper that calls a captured `Fn` closure moves like any other.

The result of a call is such a capture when the called function returns a closure, or when its generic result can only hold a closure that an argument gives it: `(later size triple)` with `(defn later (a b) b)` is the function `triple`, whatever `size` is.

A function read out of a value whose type holds a written function type, as `(unwrap fs)` reads one with `(fs (option (fn (int) int)))`, is a Rust `fn` pointer and is Copy, so every closure can read it.

A value whose type is not Copy only because it holds such a function type, as `fs` itself, is Copy too, unless it holds a closure that owns a capture.

The compiler does not know whether Rust copies a type that a `deftype`, or a `defenum` with a `rust` clause, names, except for the types that the prelude lists under `copy` and for `vec`, `box`, `iterator` and the maps.

It does not count a capture of another such type as taken, so a program that uses the value again reaches rustc, which reports `E0382` when the type is not Copy.

A closure that moves only captures of such types, alone or inside a `pair` or an `option`, is `FnOnce` when a name binds it or a call takes it.

When the closure is instead put into a variant such as `some` or a struct that `new` builds, or is the item of an `assoc`, or is the value of a `do`, an `if` or a `match`, its kind is what its other captures decide, and rustc judges a second call.

A use of a capture that a returned closure has taken is then `L0501`.

Its help says to bind a clone before the closure, or, for a function or a value that the program changes, to use it in only one closure.

A closure that leaves a `let`, a `do` or a `match` arm and captures a local bound there is a `move` closure by the same rule: it takes that local, and it copies its other captures when they are all Copy and it changes none of them.

So `(let (v 2) (fn () (+ outer v)))` emits `move || outer + v`.

When the closure leaves several nested blocks, the outermost block that it leaves decides which captures are its other captures, so `(let (a 1) (let (b 2) (fn () (+ a b))))` emits `move || a + b`.

A function or a `loop` that the closure leaves inside the block does not change this: `(let (m 3) ((fn () (fn () m))))` emits the inner closure as `move || m`.

A local that holds a reference to a reference does not make the closure `move`: in `(let (q (ref r)) (fn () (len (deref q))))`, the closure borrows what `r` refers to, and a `move` closure would keep the borrow of `r`.

A name that a `match` arm binds is the exception when the closure returns a borrow of it, because no closure can lend out what it owns: in `(local f (match (str "ab") (y (fn () (as-str y)))))`, the closure borrows `y`, which `docs/language/loans.md` keeps past the arm.

This holds only when the closure captures no other local of the arm that is not Copy, and when `y` is a name that the arm can keep.

When it changes another capture, captures one that is not Copy, or changes a local that a later form of the block reads, it still borrows the block's local, which is `L0510`, unless its body moves that local or a `match` arm binds it and keeps it past the arm.

A body moves a local that is not Copy when it passes the local by value. A closure that a program function returned is such a local, so `(let (b (same (fn () 2))) (fn () (+ (len n) (call1 b))))` takes `b` and borrows `n`.

A closure that only calls `b` takes it when the function that returned `b` is emitted with an `impl FnOnce` result, and borrows it when the result is an `impl Fn` or an `impl FnMut`.

One signature serves every call, so one call `(same (fn () (eat s)))`, whose closure moves `s`, makes the result of each call of `same` an `impl FnOnce`.

The compiler reports the `L0510` of a block's local only when it knows the source of every closure that the borrowing closure captures, at any depth: a closure that the program writes there, or a direct call of a `defn` whose own result type is a function type, each through a `let`, a `local`, another name, or an `if`, a `match` or a `do` that gives only such closures.

Any other source is unknown, such as a function that returns its type parameter, a name that a pattern binds, `first`, `unwrap`, a trait method or a parameter. The compiler then reports no `L0510`, and rustc judges the program.

In `(let (y (keep (made 2))) (fn () (+ (len k) (call1 y))))` with `(defn keep (x) x)`, the closure takes `y`, so the program runs.

The type parameter of a function that the program calls at one type only is that type in the emitted Rust, so `(same (fn () n))` counts as a call of a function whose result type is a function type when every call gives `same` a function.

Whether a call's result is an `impl FnOnce` is known only when the program has no other error. Beside another error, the compiler leaves out the `L0510` when a captured closure is the result of a call.

A name inside an operand that a `rust` template never runs is no borrow, because the emitted Rust does not hold it. A template never runs an operand that it does not write, or that it writes only inside `stringify!`.

With `(def skips (rust "1" (where (a) (fn (a) int))))`, the closure `(fn () (set! c (+ c 1)) (skips (do y)))` can leave the block of `y`, while `(+ (skips (do y)) y)` in its body is `L0510`.

A closure leaves a block only when something takes the value of the block. A block in statement position drops the closure at once, so `(do (let (m 3) (fn () (+ (len n) m))) (println n))` runs, and so does a block that a `rust` template is passed and does not write.

A returned closure has a drop, which Rust runs after it drops the locals of the block, so `(let (m 3) (same (fn () (+ (len n) m))))` is `L0510` even in statement position. So is a block bound to a name that nothing reads, or to `_`, because Rust counts the binding as a use.

A `move` closure still lends each outer Copy capture it copies until the last use of the closure value, so a later `set!` of `bonus` while the inner closure is still used is `L0518`, as it is for a closure that borrows.

A read through another closure is any other closure of the returning closure that captures the changed local, so that use is `L0518` rather than a read of a stale copy.

A closure that only borrows or copies its captures is Copy and can be passed more than once.

An `if`, a `match` or a `loop` gives a Copy closure when each of its results is one, apart from a `recur` and a template that never returns.

A closure that passes a capture to a `{&N}` placeholder borrows it.

A local `FnMut` closure emits as `let mut`, because Rust takes such a closure mutably.

So does a local that holds an `FnMut` closure in a part of a `pair` that the program calls in place, and a pattern binder of such a value emits as `mut`: `((first held))` in `(let (held (pair (fn () (push! v 2) (len v)) 1)) ...)` emits `let mut held`.

A call in place of an `FnOnce` closure in a `pair` moves that part, so a later use of the part or of the whole pair is `L0501`, and the other part stays usable.
