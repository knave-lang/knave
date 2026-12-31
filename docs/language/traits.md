# Traits

## Define and implement a trait

A program defines traits and implements them.

An `impl` names a struct, an enum, a primitive such as `int` or `bool`, `string`, or an applied type such as `(vec int)`.

An unknown name in the implementor is a type variable, so `(impl sized (vec a) ...)` implements `sized` for every vector and emits `impl<A> Sized2 for Vec<A>`.

A bare type variable is an error, because an `impl` must name a type around it.

The compiler infers the bounds on an impl's type variables from the method bodies and emits them on the impl head, as `impl<A: Clone> Sized2 for Vec<A>`.

A written bound waits for a program that needs one.

A trait declares an associated type with `(type item)`.

A method's type names it as `item`, and the trait emits `Self::Item`.

An impl states it with `(type item a)`, and every associated type the trait declares must appear exactly once in the impl.

A bound `(c (container item))` means `C: Container<Item = item>`.

Associated types need the compiler because only the compiler adds the trait item, infers the implementor's type and emits `type Item = ...`.

An unsized implementor such as `str` must take every receiver by reference.

A `rust` clause binds only traits that Rust defines.

A program defines a trait with the prelude's `deftrait`, which expands to the kernel's `trait`. A docstring is the first form after the name.

A `deftrait` with a `rust` clause that declares a method can also be implemented, and the compiler emits the Rust `impl`.

The method's name and signature come from the `deftrait`'s `method` entry, so the program writes only the method body.

Its implementor must be a struct or enum of the program, because Rust's coherence rule rejects an implementation for a type outside the crate.

The `deftrait` may also state a `(help "text")` line, which the compiler shows when a struct or enum of the program does not implement the trait.

A trait that declares no method shows its help for every type that does not implement it, because no program can implement such a trait, so the help is never about writing an implementation.

Two written impls of one trait whose implementors unify, such as `(display (tree int) ...)` beside `(display (tree a) ...)`, or a written impl beside a `derive` that lists the trait, are `L0459`, so rustc's `E0119` never reaches the user.

The prelude's `destructor` trait is Rust's `Drop`.

Its one method is `drop`, which takes `(mut self)`, so `(impl destructor session (drop (self) (println "closed")))` emits `impl Drop for Session`.

The method runs when a `session` is dropped, before its fields are.

A program cannot call the method, `L0475`, because Rust refuses such a call.

A value is dropped when the name that owns it goes out of scope, and names of one scope drop in the reverse of the order that binds them.

Rust limits where a destructor may stand and what may leave a value that has one. The compiler reports each limit itself, for `destructor` and for every `deftrait` that names Rust's `Drop`:

- An `impl` covers every type that a generic struct or enum can hold, so `(impl destructor (labeled int) ...)` is `L0476`, and so is an `impl` that names one type parameter twice.
- The body needs no trait of a type parameter, `L0477`, because a struct or an enum declares no trait for its parameters. The compiler infers such traits for the `impl` of any other trait.
- A type with a destructor is not `copy`, by a `derive` or by an `impl`, `L0478`.
- No part moves out of a value that has a destructor, `L0522`.

  A `match` that binds a part that is not `copy` moves it, even if the arm only reads the name, and an `assoc` or an `update` moves each field that is not `copy` and that it takes from the old value.

  An update whose base is a field of such a value, as `(assoc (:items kept) 0 9)` is, moves that field out, at any depth, unless every field that the update takes is `copy`.

  An `assoc-in` along a path through such a value and an update in a `->` that reads such a field move it too, and `check` reports each written update once.

  For a map field the help says that `set!` changes only a key that the map already has, and that a new key needs a new map in the field.

  A `mut` borrow is not `copy`, so a part or a field that holds one moves too.

  A `match` on `(ref value)` or `(mut value)`, a pattern that reads through a borrow, a pattern that binds only `copy` parts, a name for the whole value and any other field read take nothing out.

  A pattern that only tests a part, such as a string literal or a pattern inside a boxed part, takes nothing out either, because the emitted guard borrows that part.

  A part whose type is a type parameter is `copy` when the parameter is, by a written or an inferred bound, or when every call gives the function the same `copy` type.

## Methods

```lisp
(deftrait shape
  (area (fn ((ref self)) float))

  (scale!
    (fn ((mut self) float) unit)))

(impl shape circle
  (area (c)
    (* 3.0 (:radius c) (:radius c)))

  (scale! (c factor) (do)))
```

`self` is a type variable bound by the trait.

A method is an ordinary function type whose first parameter states the receiver's ownership: `self`, `(ref self)` or `(mut self)`.

Such a method emits a Rust receiver, `fn area(&self) -> f64`, and a call emits `c.area()`.

On an indexed element, the call names its trait instead when Rust could pick another method of the same name, as [Call sites](arguments.md#call-sites) says.

A `(mut self)` method takes a name of its own in the emitted Rust when Rust could mistake it for another method, as [Names of methods that change their receiver](#names-of-methods-that-change-their-receiver) says.

Every other method has no receiver and emits an associated function, `Shape::name(...)`.

A call picks the implementor from the type of a parameter or the result that is `self`, so a method whose signature never mentions `self` is an error at each call and each method value, `L0456`.

A signature that mentions `self` only through an associated type, as `(fn (item) int)` does, never mentions `self` either.

A method whose signature holds `self` inside another type, as `(vec self)` does, emits `where Self: Sized` on that method, not on the trait, because a Rust container holds only sized values.

A default method whose signature holds `self` by value, as `(twin (fn (self) self) self)` does, emits it too, because its body holds a value of the implementor.

A method value such as `(map shapes area)` emits a path, `Shape::area`.

A method with a body after its type has a default.

An impl may leave that method out, and the body emits inside the Rust trait item; an impl that writes the method overrides the default.

A trait head that is a list holds the trait's name and then its supertraits: `(deftrait (shape (display) (clone)) ...)` emits `trait Shape: std::fmt::Display + Clone`.

Every implementor must implement each supertrait, and the compiler reports a missing one at the impl.

A default method and a supertrait need the compiler because a macro cannot add a body or a bound to a Rust trait item.

An `impl` writes each method like `defn`.

Its parameter types come from the trait, and the first parameter emits as Rust's `self`.

A trait signature owns its lifetimes: the compiler adds the shared lifetime there, and an impl copies the parameter types exactly, except that a method without a receiver narrows the shared lifetime to the parameters whose borrows reach its result.

An impl for a type that holds a borrow writes the type with its lifetime, as `impl<'a> Finder for Snippet<'a>`, and its methods elide every lifetime Rust elides, so `(badge (fn (int (ref self)) (ref str)))` emits `fn badge(year: i64, c: &Self) -> &str` there.

Its methods write `Self` in a parameter or a result wherever the trait writes `self` there, so `(twin (fn (self) self))` emits `fn twin(self) -> Self`, `(fn (self) (vec self))` emits `-> Vec<Self>` and `(newer (fn (self self) self))` emits `fn newer(self, other: Self) -> Self`.

A receiver taken by value lends no lifetime for Rust to elide in the result, and a parameter written as `Car<'_>` would take a lifetime of its own that a `Self` result cannot return.

A missing method, an extra method and a method the trait does not declare are errors.

An `impl` may name a trait and a struct or enum from any visible module.

Every module of a program is one Rust crate, so Rust's coherence rule never rejects such an `impl`.

A method name is a top-level name, so two traits in one module cannot share one; `use` picks between modules.

## Names of methods that change their receiver

A `(mut self)` method whose Rust name could be mistaken for another method emits under a name made of the trait and the method: `(extend! xs (len xs))`, with `extend!` a method of a trait `showing` on a vector, emits `xs.showing_extend(crate::rt::length(xs.len()))`.

The trait holds one method, with the new name, and each `impl`, call and method value uses it.

The call stays a method call, so Rust lends the receiver only after the arguments run, and an argument may read the receiver.

The method takes the new name in each of these cases:

- An `impl` of the trait names a type from Rust, such as a number, text or a vector, because Rust may define any method there.
- A trait that Rust's prelude brings into every file has a method of that name, such as `max` or `into`.
- Another trait with a method of that name that has a receiver is in scope in the same emitted Rust module. A trait is in scope in a module that defines it, and in a module that calls one of its methods that have a receiver.
- The bounds of one type parameter, or the supertraits of one trait, bring both this trait and another trait with a method of that name.
- The bounds or the supertraits bring this trait and a Rust trait whose methods the compiler does not know, such as `hash`: a `deftrait` with a `rust` clause that declares no method and that is not a trait of Rust's prelude.

Every other `(mut self)` method keeps its name, so `(grow! c 1)` on a struct emits `c.grow(1)`.

If the new name could be another method too, it also holds the last segment of the module's path, as in `counters_tally_reset`. That happens in each of these cases:

- Two methods of the program would take the same new name, such as those of a trait `tally` in each of two modules.
- A method of a trait of the program, with or without a receiver, or the getter of a `has` field already has that name.
- The name starts with a word that starts a longer method name of Rust, as `push_str` does for a trait `push` with a method `str!`.

If the name with the module could still be another method for one of these reasons, it also ends in a number, as in `main_tally_reset_2`. A module `shrink` with a trait `to` and a method `fit!` gives `shrink_to_fit_2`, because `shrink_to_fit` is a method of a vector.

If the program may use a crate, each new name holds the module and ends in a number, as in `main_captures_size_2`, because the compiler does not read the methods of a crate. A program may use a crate in each of these cases:

- The `rust` text of a type or a trait does not surely name the standard library: it holds a path outside `std`, `core`, `alloc` and `crate::rt`, or a name that is not a Rust keyword, a built-in type or a name of Rust's prelude.
- A `rust` template, one of its clauses or a `text-view` holds such a path, as `"finder::mark({0})"` does, a `use` of anything outside those roots, a call of a macro that the standard library does not define, or a call of `include!`, which brings in code from another file.
- A `rust` template defines a trait, an `impl` or a macro, because that Rust may hold a method too.

The rule counts each text of the program, whether or not it stands near a call of the method. A template that names a type or a trait of the program by a path, as `"Showing::label({0})"` does, counts as well. A template that only calls methods, as `"{0}.label()"` does, does not count.

A `::` that does not follow the name of a path segment counts too, whatever stands after it, as in `"::std::mem::take({0})"`, `"Vec::<i64>::new()"` or `"<i64 as Default>::default()"`.

In a template, a bare name in type arguments does not count, so `"std::mem::size_of::<Parcel>()"` does not.

A string literal or a comment names nothing. A string or a character directly after another literal or a `#`, as in `"concat!(\"a\" \"b\")"`, counts too, because Rust may read its first letters as a part of what comes before it.

A new name whose first word cannot start a Rust identifier, such as that of a module `2048`, starts with `_`, as in `_2048_push_label`.

A trait with a `rust` clause keeps its names, because Rust or a library defines it.

A `rust` template that calls such a method writes the new name, as `"{0}.showing_extend({1})"`. If it names the trait by a path, the name holds the module and a number, as in `"Showing::main_showing_extend_2({0}, {1})"`.

A template that writes the old name, as `"{0}.extend({1})"`, calls Rust's method or fails in rustc.

## Traits across modules and as objects

`(export shape)` exports the trait and every method it declares, as `(export shape)` exports an enum and its constructors. `(use shapes shape)` imports the trait and every method it declares. A method name that clashes with a name the module already binds is the existing duplicate-name error.

A trait emits in its own module's Rust `mod`, with the visibility the emitter gives an exported struct.

An `impl` emits in the `mod` of the module that writes it.

A module that calls a method with Rust method syntax has the trait in scope: the compiler emits a Rust `use` of the trait at the top of that module's `mod`, once per trait and only in a module that needs it.

A method value emits the trait's path from the calling module, as `Shape::area` with the `use` or as a full path without one.

A method is an ordinary function: `(area c)` is a call, and `(map shapes area)` passes the method as a value. A call on an unknown type adds the trait's bound, as `<` adds `ord`, and a written signature stays exact.

In a type position, `(box shape)` where `shape` is a trait emits `Box<dyn Shape>`.

A `(box value)` whose expected type is `(box shape)` emits the coercion to the trait object, and the only allocation is the `box` the source writes.

A boxed value calls the trait's methods as any value does, as `(area shape)` does.

A trait is boxable when every method takes `(ref self)` or `(mut self)`, no method is generic, no method returns `self` by value, and the trait declares no associated type.

A trait that is not boxable is an error at the `(box ...)` type, `L0448`.

A trait object needs the compiler because only the compiler knows a trait's implementors and emits the coercion.
