# Closure captures

## Closures that a function returns

A closure that reaches the result of a function or of a closure is a `move` closure, except in each of these cases:

- It changes a capture from outside that function or closure, directly or through another closure.
- It reads a capture from outside that function or closure that is not Copy, directly or through another closure.
- It changes a local of its returning closure that the returning closure reads after the closure is made. The change and the read can each be direct or through another closure.
- It reaches the result only through an opaque Rust type with no `yielded` mark, and something else still uses what it captures. That is so in each of these cases:
  - An earlier form reads a capture that is not Copy, or a part of it, and leaves a result that can hold a borrow and is still in scope. Such a result is a reference, a closure, an opaque value, a pipeline, a name that a pattern binds to a borrowed part, or a value that holds one of these.
  - The call that takes the closure, or a call around it, also takes a borrow of a capture that is not Copy, before or after the closure.
  - Another closure that changes a Copy capture, or any other `mut` borrow of it, is used after the closure is made.
  - It captures a local that it changes or a parameter that the function changes for its caller, and a later use or another closure reads that local or parameter.
  - It captures a value that holds a closure which changes a capture, directly or through other values, and a later use or another closure uses that value or what its closure captures.
  - It captures an opaque value, directly or through other values, and a later use or another closure uses that opaque value or a capture that is not Copy of a closure in it.
  - It captures a value of a Rust type that the compiler does not know to be Copy or not, and a later use or another closure uses that value.
  - It captures a `mut` borrow, or a value behind one, and a later use or another closure uses the local that holds that borrow. The borrow can be the local itself or sit in a field of it at any depth.
  - A local holds it, something takes it from that local, and the local is used again, in a later form, in the same call or in a later pass of a loop. This case covers only a use that is not `L0501`: the closure owns no capture but takes a `mut` borrow.
  - The text of a template takes it and also uses it in another way, calls its `clone`, or uses it in a way that the compiler cannot tell.
  - A local holds it, and something takes it from that local in a place that can run again and that does not bind the local. A plain call takes nothing.
  - It is written in a place that can run again, and it takes a value that this place does not bind.

These places can run again:

- The body of a closure. The body runs once when the closure is an argument for a `fn-once` parameter of a function, but the type of a template does not show that.
- An argument of a template, when its placeholder stands in a closure, in the body of a loop or in a macro of the text. A placeholder does not, when the text uses its arguments more than once or out of order, because each argument is then bound to a name first.

A `loop` form is not in this list, because a later pass that uses a taken value again is `L0501`. When the argument of a template can run again and stands in a `move` closure of the text, that `move` closure owns the captures.

A local that a `set!` changes, or that a call can change, holds each borrow that the `set!` or the call takes, beside the borrows that it already held.

The end of the scope of a closure, an opaque value, a value with a destructor or a value of a Rust type without `(drop none)` counts as a use of each borrow that it holds. So does the end of the scope of a value that holds one of these in a part, a field or a payload.

A result is in scope until the scope of its local ends, even when its value moves earlier or nothing uses it again. The compiler does not ask whether the result holds a borrow of the capture. It asks only whether the form that made the result, or that stored a value in it, reads the capture, directly or through another such result.

A temporary that a call borrows, or that a `match` takes apart, is in scope until the statement that makes it ends. The text of a template can make a temporary too, so a borrow that a call of a template takes is in use until that same statement ends, whatever the types of the call are.

A form of a body before its last form is such a statement, and so is the condition of an `if`. The value of a `let` and the first value of a `loop` parameter are each a statement too, unless the type of the local can hold a borrow. Then the temporary can live as long as the local.

The compiler cannot see which borrows a program's `deftype` or a `defenum` with a `rust` clause holds, so the result of a call counts as holding each borrow that the call takes when its type is or holds one of these.

In these cases the closure borrows its captures, because a copy would leave the outer local unchanged or moved, or would hide the change from the later read, or because the capture cannot move while it is borrowed.

A closure that only such a borrowing closure holds does not reach the result, so it borrows its captures too.

A closure that a call takes reaches the call's result when the result's type is or holds one of these:

- a function type
- a type with a `yielded` mark
- an opaque Rust type, whatever its text says

The compiler reads this from the types and not from the template. So a template that calls the closure at once and returns an opaque value counts as one that keeps it.

Every such template follows this one rule: the closure owns what it captures, and a later use of an owned value that it took is `L0501`. So a function that gives a closure to a template that calls it at once may need a clone of the value.

A value with a destructor that such a closure takes drops when the closure does, in the order in which the closure holds its captures. When the template calls the closure at once, the value drops before the forms after that call run.

A `yielded` mark on the type, or a use of the value after the closure is made, changes when that value drops only as the rules above say.

In `(fn (x) (fn (y) (+ x y bonus)))`, the inner closure is `move`, and copies `bonus` when it is made.

A closure that a function returns, or that its returned closure calls, takes each capture that is not Copy when it is made, so no later use can read that capture.

It takes only what it uses: a field read takes that field, `assoc` takes the fields it does not list, and a `match` that only binds Copy fields of a struct takes nothing.

No part can move out of a value whose type has a destructor, so a closure that would take a part of such a value takes the whole value, and one that uses only its Copy parts takes nothing.

A `match` on a field takes the whole field unless the field is Copy.

A part whose type is a type parameter is Copy when the parameter is, by a written or an inferred bound, or when every call gives the function the same Copy type.

A `match` takes each part that it tests against a literal or against one variant of several.

The parts of a pair, a struct or an enum with one variant count one by one, so a closure that tests the first part of a pair leaves the second part, and a later `match` in the same body reads only the parts that its patterns test or bind.

A `set!` of a field that a closure took gives the field a new value, so a later use can read it.

A pass of a closure to a closure that a `let` or a `local` binds lends it. Whether a `rust` template lends or takes a closure depends on its text, and not on its type:

| The text | What the call does to the closure |
| --- | --- |
| calls it, as `{0}()`, borrows it, as `&{0}`, or calls its `clone` | lends it |
| discards it, as `let _ = {0};` | lends it |
| binds it to a plain name, as `let work = {0};`, or gives it back, as `{0}` or `return {0}` | takes it |
| passes it on to a function or a method, or puts it into a tuple, an array or a struct literal | takes it |
| uses it in a `move` closure, as `move || {0}()` | takes it |
| uses it in any other way, as `match {0} { work => work }`, `let ref work = {0};` or an argument of a macro | counts as lending it, and the closure borrows |

An alias, a `pair` and every other value that a closure goes into takes the closure too. A closure that owns a capture is not Copy, so a use of its local after something took it is `L0501`. The way out is to write a second closure over a clone of the captured value.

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

The first value of a loop parameter is read before the body of the loop, so it is no use of a capture that a closure in the body takes. A value that a `recur` passes is one.

Its help says to bind a clone before the closure. For a function, and for a value that the program changes and that another closure uses, the help says to use it in only one closure.

A `move` closure still lends each outer Copy capture it copies for as long as the closure value lives, so a later `set!` of `bonus` while the inner closure is still used is `L0518`, as it is for a closure that borrows.

A read through another closure is any other closure of the returning closure that captures the changed local, so that use is `L0518` rather than a read of a stale copy.

A closure that only borrows or copies its captures is Copy and can be passed more than once.

A closure that passes a capture to a `{&N}` placeholder borrows it.

A local `FnMut` closure emits as `let mut`, because Rust takes such a closure mutably.

So does a local that holds an `FnMut` closure in a part of a `pair` that the program calls in place, and a pattern binder of such a value emits as `mut`: `((first held))` in `(let (held (pair (fn () (push! v 2) (len v)) 1)) ...)` emits `let mut held`.

A call in place of an `FnOnce` closure in a `pair` moves that part, so a later use of the part or of the whole pair is `L0501`, and the other part stays usable.
