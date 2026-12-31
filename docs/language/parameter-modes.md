# Parameter modes

## How ownership is written

Ownership is part of the type, as in Rust. `(ref t)` is `&T` and `(mut t)` is `&mut T`. Type inference ignores ownership except where it is written, and a separate pass decides how each parameter is passed.

## Modes

A parameter without a written type gets the cheapest mode its uses need: copy for a Copy type of 16 bytes or less, then ref, then mut, then own.

A type whose size the compiler cannot compute, such as a type parameter, counts as 16 bytes or less.

A use through a call follows the called function's mode, and the modes are recomputed until nothing changes.

A `set!` of the whole parameter is a `mut` use, and so is passing the parameter or one of its fields to a `mut` parameter, for every type ([RFC 0060](../../rfcs/0060-set-infers-mut.md)): `(defn bump! (x) (set! x (+ x 1)))` emits `fn bump(x: &mut i64) { *x += 1 }`, `(bump! total)` emits `bump(&mut total)`, and `total` changes.

`(defn grow! (b) (add! (:items b) 1))`, where `add!` pushes onto its first parameter, emits `fn grow(b: &mut Bag)` and `add(&mut b.items, 1)`.

A read of a Copy parameter needs no ownership, whatever its size, so a change outranks it: `(defn step! (p) (set! p (flip p)))` on a `(pair int i128)` emits `fn step(p: &mut (i64, i128))` and `*p = flip(*p)`.

A use that moves a value that is not Copy still outranks `mut`, so `(defn append (s) (set! s (str s "x")) s)` keeps `fn append(mut s: String)`: the caller gave the value up.

The rule is the same for a function called at several types. `(defn step! (p) (set! p (flip p)))`, called on a `(pair int int)` and on a `(pair int bool)`, emits `fn step<A: Copy>(p: &mut (i64, A))`, and each caller sees its value change.

Such a function takes a `mut` parameter whether or not a caller reads the value afterwards. So an argument that is no place, such as the literal in `(step! (pair 1 2))`, is `L0514`, as it is for a function called at one type.

When a use in the body moves the changed parameter, as `(flip p)` does, the compiler infers the `copy` bound of [Copy types](#copy-types) for it. So a caller that passes a `(pair int string)` to `step!` gets `L0404` at its argument.

When every caller passes one type that is not Copy, the function gets no bound and owns the value.

Two functions keep a parameter by value that they replace, so the caller sees no change, and a caller that reads a moved value afterwards gets `L0501`:

- a function whose `match` binds the whole parameter to a name, as `(match p (whole (keep whole)))` and the last arm of `(match p ((some x) x) (other (keep other)))` do
- a function called at one type that holds a borrow, such as a `(pair str str)`, that replaces the parameter inside the `match` arm that binds its parts, as `(match p ((pair a b) (set! p (pair b a))))`, and also moves it

A closure's own parameter and a `loop` binder stay by value, so a `set!` on one changes the local copy, as `|mut x: i64|` does. A changed closure parameter that holds a borrow gets a local of its own, `let mut x = x;`.

A body that wants a value of its own binds a copy first, as `(let (limited x) ...)`.

Such a parameter lends to the result only when the result borrows from it, as `(ref x)` does, which emits `&*x`.

A copy, as in `(make-adder x)`, lends nothing.

Otherwise a result that holds a borrow stays `'static`, and a closure or iterator result leaves the parameter's lifetime out with `+ use<...>`.

A parameter that is not Copy leaves only a closure result, because a returned iterator such as `(map (iter items) f)` can borrow it, so the caller cannot read a changed `string` while such an iterator lives.

A closure result that holds a local that may borrow, such as `it` in `(let (it (iter items)) ...)`, keeps the lifetime of each parameter that the local is built from, through other such locals, so `items` keeps its lifetime while a changed Copy `x` beside it still leaves its own out.

A local closure counts only through what it captures, so one that captures nothing keeps no lifetime.

A parameter read only as a copied value, as `x` in `(take (iter items) x)` or `(:n lim)` for a Copy field, is not a source.

The value of each `set!` of the local, and each `recur` argument for a `loop` binder, adds to its sources.

A closure result that keeps the elided borrows of two or more parameters gives them one named lifetime, because Rust can tie the result's hidden type to only one of them.

`(defn pick (m z) (match m ((some xs) (sizer xs)) (none (sizer z))))` emits `fn pick<'a>(m: &'a Option<Vec<i64>>, z: &'a [i64]) -> impl Fn() -> i64`, and so does a local that ends up holding borrows of two parameters, as `(set! it (iter items))` in the body of `(let (it (iter other)) ...)`.

When the function already has the shared lifetime `'a`, those parameters take it.

A result that leaves out a parameter with `+ use<...>` names the lifetime of even one kept borrow, and gives each other parameter it does not leave out a lifetime of its own.

A closure that reads a `match` binder of a changed parameter, as `(match x (v (fn () v)))`, holds that binder, and the binder is the parameter's borrow, so the result keeps the parameter's lifetime and the caller cannot read the value while the closure lives.

`L0517` does not report it, because the closure never names the parameter.

A closure result keeps the lifetime of each borrowed parameter that it holds, directly, through a local or through a call it returns, and leaves out every other one with `+ use<...>`, so `(defn counter (items) (let (count (len items)) (fn () count)))` keeps no borrow of `items`.

A call that passes a temporary, such as `(str "ana")` or `(vec 1 2 3)`, for a parameter that the result keeps is an error, `L0520`, at the argument, when the result outlives the statement: bound with `let` or by a `loop`, or returned.

The call may also sit inside the value, as a part that a struct or enum construction builds, or an argument of a call whose type is a type argument of the call's result, as each element of a `vec` is, such as `(sizer (vec 1 2 3))` in `(pair 1 (sizer (vec 1 2 3)))` or `(vec (sizer (vec 1 2 3)))`.

The temporary would be dropped at the statement's end while the result still borrows it.

Its help binds the value first, or, for a returned result, takes the value as a parameter of the returning function, because no local of that function outlives the result.

A closure's own parameter stays by value, so a closure that returns a result keeping that parameter, directly as `(fn (xs) (sizer xs))`, through a field as `(fn (b) (sizer (:items b)))`, or through a local it moves into as `(fn (xs) (let (ys xs) (sizer ys)))`, is an `L0520` at the parameter's use, with a help that captures the value instead of passing it.

A parameter of the returning `defn` with a written type that owns its value, such as `(moved string)`, is dropped when the function returns too. So a result that keeps it, directly, through a field, through a `let` or a `match` binder over it, is an `L0520` at its use.

The help wraps the written type in `ref`, or leaves the written type out when the called function changes the parameter.

A `loop` binder owns its value, so for a `loop` binder that the parameter moves into the help also passes the parameter to the call itself.

When the result's own type shows the borrow of a parameter or a local of the returning function or closure, as `(fn (xs) (first-of xs))` or `(fn (xs) (let (ys xs) (first-of ys)))` for a `first-of` whose closure returns a reference, the return is an `L0510` instead, and no `L0520` repeats it.

The same holds for each other argument that keeps the value, as `(as-str k)` in `(pair (viewer k) (sizer (as-str k)))` for a `viewer` whose closure returns a reference, in either order of the calls. The `L0510` then prints the help of the `L0520` it replaces.

An argument that holds two values, as `(vec (as-str k) (as-str (str n)))`, keeps the `L0520` of the value that no `L0510` reports.

A type error inside an argument that an `L0520` reports shows once the `L0520` is fixed.

A reference into a place, as `(as-str s)` or `(at names 0)`, borrows no temporary.

A reference into a temporary, as `(as-str (str "ana"))` or `(at (vec 1 2) 0)`, is checked as the temporary it points into, through each call whose result borrows from an argument, and so is a borrow held inside an owned argument, as `(vec (as-str (str "a")))`.

[dropped-temporaries.md](dropped-temporaries.md) says when the result keeps only what lies beneath a temporary, and which temporaries an argument drops before the call.

A value that a local inside the argument owns, as `x` in `(let (x (str "ana")) (as-str x))`, is an `L0520` too, labeled as dropped at the end of its block.

So is a value that a local of a block the result leaves owns, as `v` in `(if c (let (v (vec 1)) (sizer v)) ...)` or in a `match` arm's `let`, also when the block returns the result through a local, as `g` in `(let (v (vec 1) g (sizer v)) g)`, and when the local takes a value moved out of a place, as `ys` in `(let (ys xs) (sizer ys))`.

Its help binds the value with `let` before the statement, with the `if` or `match` that chooses it, and makes the call after that `let`, which works even where an arm binder builds the value, as `(vec n)`.

For a local that takes a value moved out of a place that outlives the result, a parameter without a written type of the `defn` that returns the result, which the rewrite turns into a borrow of the caller's value, or a local bound outside the value that holds the result, the help passes the place, as `xs`, to the call itself instead.

Any other place is a local of the block or, when a function or a closure returns the result, a local of that function.

For a returned result, a borrow of a local of the returning function that owns its value is an `L0520` too, at the argument, labeled as dropped when the function returns, whatever the local was bound to: `name` in `(let (name (str "ana")) (greeter name))`, or in `(let (name moved) (greeter name))` for an owned parameter `moved`.

The same holds for a result that a `local` binds before the function or the closure returns it, as `g` in `(local g (hello (as-str y)))`.

A local bound to a borrow, such as a borrowed parameter, or to a value of a type parameter's type, which may be a borrow, is not reported.

A local of the returning function is checked even when the function changes it, because the local is dropped when the function returns whatever value it holds.

A `match` or `let-match` binder stands for the part of the matched value that its place in the pattern selects, when the matched value, or the `let` local it names, builds that part: a variant construction such as `(pair x y)`, or a call to a generic function that takes the part's type variable as one parameter's whole type and mentions it in no other parameter.

So keeping the half of `(pair (as-str (str "zz")) (as-str s))` that borrows `s` is allowed.

A binder directly under an `option`, or under a struct or enum whose definition has at most one lifetime or type parameter, stands for the whole matched value.

Any other binder that holds a borrow is checked only for what a block drops, as [dropped-temporaries.md](dropped-temporaries.md) says, and rustc reports a borrow it keeps of a temporary.

Neither is a value held by a `let` or `loop` local that the argument changes, by `set!`, by a `mut` argument or by a `(mut x)` borrow, since its first value may be dead before the result is read.

A borrow of such a `let` local itself that owns its value is still an `L0520`, as `y` in `(let (y (str "a")) (set! y (str "b")) (as-str y))`, since the local is dropped at the end of its block whatever it holds.

When the callee's signature ties the result to only part of the parameter's type, as a result of `(ref 'b str)` does for a parameter of type `(pair (ref 'a str) (ref 'b str))`, only that part of the argument is checked.

A `loop` binder whose type owns its value, as `s` in `(loop (s (str "zz")) (as-str s))`, is left to `L0510`.

A `loop` or `match` binder that the kept call borrows from outside its argument, whose type owns its value and whose start value or matched value is not a borrow, is a local of its block, dropped at the block's end or when the function returns.

Such a binder is `xs` in `(match (some (vec 1)) ((some xs) (sizer xs)) (none (sizer w)))` bound with `let`, or `s` in `(loop (s (str "zz")) (greeter s))` or `(match maybe ((some s) (greeter s)) ...)` returned by a function for an owned parameter `maybe`.

When the binder takes the whole of a value moved out of a place that outlives the result, as a `loop` binder does, as `v` in `(loop (ys v) (sizer ys))` for a `v` bound before the statement, or a `match` binder that binds the whole matched value or the value a construction places at its position, the help passes the place, as for a `let` local.

A binder that takes only a part of the place, as `xs` in `(match m ((some xs) (sizer xs)) ...)` for a `m` bound before the statement, gets the help that binds the value with `let` before the statement.

A binder over a borrowed parameter borrows its part, so it is not reported.

A result used inside the same statement, as `((greeter (str "ana")))`, keeps the temporary alive, so that call is allowed.

A closure or iterator nested in the result, as in an `option` of a closure, gets no `+ use<...>`, so the caller cannot read the changed value while the result lives.

A closure that reaches the result, as the tail, through a `local` in any block on the way, through a `loop`, inside a returned iterator, or by being called from a returned closure, cannot use the parameter, even to read it: that is an error, `L0517`, because the closure would keep the caller's value borrowed for as long as it lives.

The rule covers a parameter of any type that the function changes, whether by `set!`, by passing it or one of its fields to a `mut` parameter, or inside the returned closure itself.

Its help copies the value first with `(let (value x) ...)` so the closure uses `value`, with `(let (value (deref t)) ...)` for a written `(mut int)`, or with `(let (value (clone name)) ...)` for a type that is not Copy, because `(let (value name) ...)` would move the caller's value.

A closure that changes `value` then changes its own copy, so its changes no longer reach the caller: after the help, a closure that pushes onto `value` leaves the caller's vector as the function left it.

A closure passed to a call that returns a plain value, as `reduce` does, runs before the function returns and may change the parameter.

Rust cannot name an `impl Trait` parameter in `use<...>`, so a function that also takes a function or an iterator and returns a closure or an iterator is an error, `L0606`, whose help keeps the change inside the function with `(let (x x) ...)`, or `(let (s (clone s)) ...)` for a type that is not Copy.

A written `mut` parameter keeps the borrow its signature names, so it is no `L0606`, and the result keeps every borrow.

Each read of a parameter that the rule makes `mut` copies the value out, as `*x`, except where it keeps the borrow: a `set!` target, a `mut` or `ref` parameter, a written `mut` or `deref`, a field base, a receiver and a `match` scrutinee.

A written `ref` borrows the caller's value, as `&*x`.

## Copy types

A Copy type implements the prelude's `copy` trait, whose Rust path is `Copy`.

A type parameter is Copy when its `where` names `copy`.

The parameter is also Copy when one of its traits requires `copy`, as `number` does.

When a body copies a generic parameter that no written signature declares, the compiler infers the parameter's `copy` bound.

So does a `let` or `local` whose type is such a parameter, as `y` in `(defn dup (x) (let (y x) (vec y y)))` or in `(defn dup (f x) (let (y (f x)) (vec y y)))`.

So does a closure's parameter without a written type whose type is such a parameter, as `year` in `(for-each years (fn (year) (record year) (record year)))`.

A `deref` of a borrow whose referent type is open requires `copy` the same way.

A caller that passes a type without `copy` gets `L0404` at its argument, with a label at the use that copies it again or at the `deref` and a help that suggests `(clone ...)`.

A parameter that the body both changes and moves gets the bound too, as `p` in `(defn step! (p) (set! p (flip p)))`. The label of its `L0404` is at the use that moves it.

When only a loop back to the function replaces the parameter, as in `(recur (next p))`, the label is at the change, and no help suggests a `clone`.

A parameter whose field the body reads through an inferred `has` bound gets no `copy` when a struct that reaches it is not Copy, and the second use is `L0501`. A generic struct is not Copy there, whatever its type arguments.

A closure that takes such a parameter follows the same rule, whether the function writes the closure in place, picks it in a block or a branch, matches or reads it out of a value, or gets it from a call.

A call of a Rust template or a trait method, such as `unwrap`, gives the closures of each argument whose declared type names the type variable of the part that is read. So the second part of `(pair f g)` is only `g`, and `(unwrap-or f g)` can be either, because both arguments share one type variable.

The closure's second call is `L0501`, and passing it where it is called many times is `L0509`.

The rule does not find a closure that comes from one of these places:

- a parameter of the function, or a field of one
- a `set!`, a `push!` or another change that stores the closure in a value later
- a call of a function value that returns the closure
- a chain of calls that is still not followed to its end after 1000 calls

When the structs' field types differ, the function has one copy for each struct, and the second use of such a closure is checked in each copy alone.

When another struct that reaches the function is Copy, the `L0501` or the `L0509` labels the first call that passes the first such struct in source order, and its notes name the struct and each function that passes the value on, as `` `b` is not Copy because `f` is called with `pet` `` and `` `g` passes `x` to `f` ``.

The label and the notes come with a second use of the parameter itself. They also come with a closure that meets both of these conditions:

- The closure is the direct, block or branch value of its `local` or of the argument that passes it.
- Each value that the closure took is such a parameter or another closure that meets both conditions.

Any other closure, such as one behind an alias, a pattern or a call, gets the error without the label and the notes.

A written signature is exact: if it declares the parameter without `copy`, the second use is an error that suggests `(a copy)`.

## Written types

A type written without `ref` or `mut`, in a `type` signature or a binder annotation, means owned, as in Rust.
