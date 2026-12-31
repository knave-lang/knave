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

A `move` closure still lends each outer Copy capture it copies for as long as the closure value lives, so a later `set!` of `bonus` while the inner closure is still used is `L0518`, as it is for a closure that borrows.

A read through another closure is any other closure of the returning closure that captures the changed local, so that use is `L0518` rather than a read of a stale copy.

A closure that only borrows or copies its captures is Copy and can be passed more than once.

A closure that passes a capture to a `{&N}` placeholder borrows it.

A local `FnMut` closure emits as `let mut`, because Rust takes such a closure mutably.

So does a local that holds an `FnMut` closure in a part of a `pair` that the program calls in place, and a pattern binder of such a value emits as `mut`: `((first held))` in `(let (held (pair (fn () (push! v 2) (len v)) 1)) ...)` emits `let mut held`.

A call in place of an `FnOnce` closure in a `pair` moves that part, so a later use of the part or of the whole pair is `L0501`, and the other part stays usable.

## Closures that an opaque value holds

An opaque value is a value of a `deftype` whose Rust text starts with `impl `. A closure given to a `rust` template that returns one borrows its captures, unless the rules below make it a `move` closure. A type with a `yielded` parameter does not need them: its closure is one that the function returns.

The closure takes its captures only if all of this holds, and only if the rules for the kind of text, further below, hold too:

- The closure is written as an argument of the template.
- The call of the template is the result of a `defn`, alone or in an option, or a local that is the result holds it.
- No other form of the `defn` names a captured local, and each captured local is bound in the same body as the closure, with no loop between the two.
- The text of the template names the argument once, as its last value or as an argument of its outermost call.

`"{0}"` and `"{{ f(); {0} }}"` give the argument back as their last value. `"{1}.map({0})"` and `"std::iter::repeat_with({0})"` pass it to their outermost call.

```lisp
(deftype (thunk result) (rust "impl Fn() -> {0}"))
(def keep (rust "{0}" (where (a) (fn ((fn () a)) (thunk a)))))

(defn adding (a b)
  (keep (fn () (+ a b))))
```

`adding` returns `move || a + b`.

A text such as `"move || {0}()"` takes the captures by its own `move`, so the compiler writes no second one, which would make the outer closure `FnOnce`.

A closure that a text gives back takes its captures only if a `move` changes nothing about how it holds each one, as with one shared borrow that a parameter brings in, or with a value that it owns. If any capture is in this list, the closure borrows all of them:

- It reaches a value of a `deftype`, as a local, as a field or through a borrow. The Rust type can be a reference, as in `(deftype view (rust "&'static str"))`, or a `Box` of one, and then the closure can leave the function without `move`. The prelude's `vec`, `box` and maps are such types too.
- It reaches a capture through a `mut` borrow, because a closure that holds the borrow is neither `Clone` nor `UnwindSafe`.
- It reaches a capture through two borrows or more, as in a `(ref (ref string))` or a borrow read from another borrow, because it would hold the outer borrow. That borrow can point to a local of the function, and its type can lack `Send` or `UnwindSafe`.
- It reaches a capture through a borrow, and the captured local is not a parameter of the `defn`. A borrow that a `let` or a pattern binds can point to a local of the function. A borrow that comes in through a parameter cannot.
- It reads a field of a value whose type is a type parameter through a borrow, because the compiler does not know what the field holds.

An owned value beside such a capture does not change this. The closure can already leave the function when Rust borrows no owned value into it: Rust moves a value that the body gives away, and captures nothing for a value that only a `_` matches or that the text of a template leaves out.

If the body reads the owned value, rustc refuses the program with `E0373`, as in this one:

```lisp
(defstruct car :make string :year int)

(defn labeled-year! ((c (mut car)) (name string))
  (keep (fn () (+ (len name) (:year c)))))
```

The same holds for an owned value beside a borrow that a `let` binds:

```lisp
(defn padded-size ((name (ref string)) (padding int))
  (let (word (ref name))
    (keep (fn () (+ padding (len word))))))
```

The same holds for a value of a `deftype` whose Rust type is not a reference:

```lisp
(deftype file (rust "std::rc::Rc<i64>"))
(def handle (rust "**{0}" (fn ((ref file)) int)))

(defn reading ((source file))
  (keep (fn () (handle (ref source)))))
```

A call can also run the closure at once and keep nothing, and it can need a closure that is `Copy`. The text shows neither. Such a program runs when the closure borrows, so a closure that a text passes to a call takes its captures only if all of this holds:

- Each capture is Copy, so the closure stays `Copy`. A shared borrow is Copy.
- No captured place is in a value whose type has a destructor, at any depth of the place and through a borrow too. `(set! (:hits t) 9)` in the closure has to change `t` itself, because the destructor of `t` can read `(:hits t)` later. The closure borrows even if it only reads the field.
- No owned capture has a type that is or holds a type parameter with a bound from outside the prelude, such as a `deftrait` of the program or of a library. `(deftrait calm (rust "std::panic::RefUnwindSafe") int)` lets the closure cross `catch_unwind` with a borrow of the value, but not with the value. This holds for a written and for an inferred bound.
- The closure reaches no capture through a `mut` borrow, through two borrows or more, through a borrow that is not in a parameter of the `defn`, or as a field of a type parameter.
- The closure returns no borrow and changes no capture that can hold one. A borrow of a capture could not leave a closure that took the capture.
- No parameter has a type that holds, at any depth, a `mut` borrow of a value that can hold a borrow. `(mut (vec (ref int)))` is such a type, and so is that type in an option, a pair, a list, a map, a struct, an enum or another borrow.
- No capture, parameter or result has a type that is or holds a function, a trait object, or a Rust type that a `deftype` of the program names. Such a type can store a borrow unseen, as a `RefCell` or a `std::thread::Scope` does.

So a function that maps with an owned text ends in rustc `E0373`:

```lisp
(deftype (lines item) (rust "impl Iterator<Item = {0}>"))
(def label-each
  (rust "{1}.map({0})"
    (where (a) (fn ((fn (a) string) (iterator a)) (lines string)))))

(defn labeled (word numbers)
  (let (name (str word "-"))
    (label-each (fn (n) (str name n)) numbers)))
```

With `(deftype (lines (item yielded)) ...)`, the closure is one that the function returns, so it takes `name` and the program runs.

A call that keeps a closure over a field of a value with a destructor ends in a rustc error too, which is `E0713` here:

```lisp
(deftype (lines item) (rust "impl Iterator<Item = {0}>"))
(def shift-each
  (rust "{1}.map({0})"
    (where (a) (fn ((fn (a) a) (iterator a)) (lines a)))))

(defstruct tally :name string :hits int)
(impl destructor tally
  (drop (self) (println (:name self) " " (:hits self))))

(defn shifted ((t tally) (numbers (iterator int)))
  (shift-each (fn (n) (+ n (:hits t))) numbers))
```

If a template keeps its closure and the program uses a captured value again, the closure borrows, and rustc refuses the program with an error such as `E0373` or `E0597` (rm-013f).
