# Lifetimes

## Borrowed results

A function may return a borrow.

When its parameters contribute more than one lifetime, the compiler adds one shared lifetime, `'a`, to the reference parameters whose borrows can reach the result and to the result, so the result may borrow from any of them.

Every other reference parameter stays elided.

A changed parameter whose value holds a borrow lends its own borrow only when the result can borrow the parameter, as `(ref a)` does.

A copy of the value, or a value built from copies, takes only the lifetime of what the value borrows.

With `(defn longer! (p q) (when (> q p) (set! p q)))` called at several types, `(defn longest! (a b) (longer! a b) a)` emits `fn longest<'a>(a: &mut &'a str, b: &'a str) -> &'a str`.

So a caller reads the argument again while it holds the result.

With one, Rust's elision decides.

A function-typed parameter whose call can return the result takes the shared lifetime in every reference position of its type, because Rust's elision does not reach through a function type: `(fn ((fn ((ref str) u16) car)) car)` emits `fn build_with<'a>(constructor: impl FnOnce(&'a str, u16) -> Car<'a>) -> Car<'a>`.

A call through a `local` alias of the parameter is a call of it.

A parameter passed to a function whose matching parameter takes the shared lifetime takes it too, so `(defn build-through (constructor) (build-with constructor))` emits `'a` like `build-with`.

It stays elided when a call of it in the body passes a borrow of a local, because that borrow cannot live as long as `'a`.

An argument outlives the body when it is a literal, a global, a parameter, a local bound to one of those, a call whose arguments all outlive the body, or an `if`, `match` or block whose every branch outlives the body.

Every other argument that holds a borrow counts as a borrow of a local.

A function type has no body to trace, so under the same condition it binds one higher-ranked lifetime over every elided borrow of its parameters and its result.

With `(defstruct user :name str)`, the field type `(fn ((ref user)) (ref str))` emits `for<'b> fn(&'b User<'b>) -> &'b str`, which accepts both a field-read keyword and a named function such as `fn name_of<'a>(someone: &'a User<'a>) -> &'a str`.

The binder takes the first name that the enclosing item does not declare.

A function type whose result holds a borrow and whose parameters hold none holds a borrow wherever it appears, so a parameter of that type that the body stores into the result shares the result's lifetime: `(type plant (fn ((fn () car)) factory))` emits `fn plant<'a>(make: fn() -> Car<'a>) -> Factory<'a>`.

A function whose parameters hold no borrow gives each elided borrow of its result `'static`, because its result has no parameter to borrow from: with `(defstruct snippet :text (ref str))`, `(defn literal-snippet () (->snippet :text "hi"))` emits `fn literal_snippet() -> Snippet<'static>`.

Such a function returns a function type whose result holds a borrow with `'static` in that result too: `(type leaf-maker (fn () (fn () car)))` emits `fn leaf_maker() -> impl Fn() -> Car<'static>`.

An `iterator` parameter whose item holds an elided borrow takes a named lifetime of its own in every elided position of the item, because Rust rejects an elided lifetime inside `impl Iterator`: `(fn ((iterator (ref str))) int)` emits `fn count_long<'a>(names: impl Iterator<Item = &'a str>) -> i64`.

One whose items can reach the result takes the shared lifetime instead: `(fn ((iterator (ref str))) (option (ref str)))` emits `fn last_name<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'a str>`.

A function-typed parameter whose result holds a borrow and that no other rule names takes a named lifetime of its own in every elided position of its type. Rust's elision would accept only a closure that works for every lifetime, and a type with no borrowed argument leaves the result nothing to borrow from.

`(fn ((fn ((ref str) u16) car)) u16)` emits `fn measure<'a>(constructor: impl FnOnce(&'a str, u16) -> Car<'a>) -> u16`, and `(fn ((fn () car)) u16)` emits `fn measure<'a>(constructor: impl FnOnce() -> Car<'a>) -> u16`.

Each accepts a closure whose car borrows a capture.

It stays elided when a call of it in the body passes a borrow of a local, or when the body passes it to a parameter that stays elided.

In a `defn`, a function-typed parameter whose result mentions a type parameter also names the lifetime of its borrowed arguments, because the caller can choose a type that holds a borrow: `(defn build-with (constructor) (constructor "Nissan" 5))` emits `fn build_with<'a, A>(constructor: impl FnOnce(&'a str, i64) -> A) -> A`. It accepts the constructors of two structs that hold a borrow.

Each parameter whose borrow the body passes to it takes the same lifetime: `(where (b) (fn ((fn ((ref str) int) b) (ref str)) b))` emits `fn build_make<'a, B>(constructor: impl FnOnce(&'a str, i64) -> B, make: &'a str) -> B`.

Only a call whose borrowed arguments are parameters, literals, globals, `let` names of those that nothing changes, or an `if`, `match` or block of those names the lifetime. The parameter stays elided when any call of it passes another borrow, such as the result of a call.

A parameter that the call borrows by itself counts as a borrow of a local, whatever its type holds, because the function owns that parameter.

With `held` of type `holder`, `(defn measure-held (measure held) (measure held))` emits `fn measure_held<B>(measure: impl FnOnce(&Holder<'_>) -> B, held: Holder<'_>) -> B`. With `held` of type `(ref holder)`, the call passes on the borrow that `held` already is, and `measure` names the lifetime.

It also stays elided when the body uses it other than by calling it, renaming it with `let` or passing it to a `defn` that names the lifetime.

It also stays elided when a borrowed parameter passed to it cannot take the shared lifetime, which holds in each of these cases:

- That parameter's borrow can reach the function's result.
- That parameter's type holds a mutable reference, a written lifetime or a Rust type that holds a borrow.
- That parameter's type gives a type that holds a borrow to a type parameter that a struct or an enum uses in a function type, a mutable reference or a Rust type: `(ref (checker (ref str)))` with `(defstruct (checker a) :test (fn (a) bool))`.
- The function returns a closure or an iterator.
- The program uses the function as a value, because Rust then accepts the function only at one lifetime.
- The body stores the borrow of another parameter, which it also passes to a function-typed parameter, and does not store that parameter's borrow. A store is a change of a parameter that keeps the borrow, in the body or in a function that it calls.

A stored borrow has the lifetime of what its target holds, so a parameter that shares it would have to live as long as the target's content:

```lisp
(defn keep! (measure out text other)
  (push! out text)
  (measure text)
  (measure other))
```

This emits `measure: impl FnMut(&str) -> B`, `out: &mut Vec<&'a str>`, `text: &'a str` and `other: &str`. When `measure` receives only `text`, it names `'a`.

A trait or impl method, with or without a receiver, names an `iterator` parameter and a function-typed parameter by the same rules, with two exceptions.

A method, with or without a receiver, keeps a function-typed parameter elided when the parameter's result mentions a type parameter or `self` and holds no other borrow: `(build (fn ((fn ((ref str) int) self)) self))` in a trait emits `fn build(_: impl Fn(&str, i64) -> Self) -> Self;`.

A method with a receiver keeps a function-typed parameter whose call can return the result elided when the parameter's type takes a borrowed argument and no parameter of the method takes the shared lifetime. The parameter and the result then share the receiver's lifetime.

A receiver method's function-typed parameter with no borrowed argument whose call can return the result takes the shared lifetime with the result, as in a function: `(pick (fn ((ref self) (fn () car)) car))` in a trait emits `fn pick<'a>(&self, _: impl Fn() -> Car<'a>) -> Car<'a>;`.

The trait's declaration and every impl agree, because each impl must match the declaration: a parameter takes the shared lifetime when the trait's default body or any impl lets its call reach the result, and stays elided when any of them calls it with a borrow of a local.

`(build (fn ((fn ((ref str) u16) car) (ref self)) car))` in a trait emits `fn build<'a>(_: impl Fn(&'a str, u16) -> Car<'a>, _: &Self) -> Car<'a>;`, and `(park (fn ((fn () car) (ref self)) u16))` emits `fn park<'a>(_: impl Fn() -> Car<'a>, _: &Self) -> u16;`.

When one body calls the parameter with a borrow of a local and another returns its call's result, the second body still takes the shared lifetime, so rustc rejects the impl.

A returned borrow of a local value is an error, `L0510`.

## Written lifetimes

A function whose result holds a borrow adds one lifetime when its parameters contribute more than one elided lifetime. Every reference parameter and the result share it:

```lisp
(type longer (fn ((ref str) (ref str)) (ref str)))
(defn longer (a b) (if (> (len a) (len b)) a b))
```

```rust
fn longer<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() > b.len() { a } else { b }
}
```

A written `type` signature with references but no lifetimes infers them the same way. Written ownership stays exact. When the parameters contribute one lifetime, Rust's elision decides, and no lifetime appears.

The compiler infers the parameter modes as well. A parameter that shares one type with another takes the value its argument refers to, not the argument's reference, so `(defn longer (a b) ...)` needs no `type` signature.

A program writes a lifetime when it wants the result to borrow from one particular parameter:

```lisp
(type first (where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'a str))))
(defn first (a b) a)
```

```rust
fn first<'a>(a: &'a str, b: &str) -> &'a str {
    a
}
```

A lifetime is declared with the type variables, as `(where ('a 'b) ...)` does.

A reference names it as its first part, `(ref 'a str)` or `(mut 'a point)`.

A written lifetime is exact, and the compiler adds no shared lifetime to a type that writes one.

On a `rust` template, a written lifetime that the result does not name promises that the Rust keeps nothing of that argument, and the compiler does not check the Rust against it: `(rust "{0}.chars()" (where ('t) (fn ((ref 't str)) (iterator char))))` breaks the promise, so a program that changes the text while the iterator lives passes the compiler's checks and rustc rejects it.

A lifetime that links positions, as `'a` links the first parameter and the result, stays named in the emitted Rust.

One that appears once and nowhere in the result emits as Rust's elided form, so `b` in `first` above becomes `b: &str`.

One inside an `iterator` item stays named even when it appears once, because Rust rejects an elided lifetime inside `impl Iterator`: `(where ('a) (fn ((iterator (ref 'a str))) usize))` emits `fn count_long<'a>(names: impl Iterator<Item = &'a str>) -> usize`.

A struct whose field stores a borrow gets one inferred lifetime parameter before its type parameters. The source keeps writing the bare type name, and the compiler fills the lifetime at each use:

```lisp
(defstruct snippet :text (ref str))

(defenum token
  (symbol (ref str))
  (number (ref str)))
```

```rust
struct Snippet<'a> {
    text: &'a str,
}

enum Token<'a> {
    Symbol(&'a str),
    Number(&'a str),
}
```

A use of a borrowed struct emits `Snippet<'_>` or the function's shared lifetime. A lifetime written in the head is exact and replaces the inferred one, as `(defstruct (label 'a) :text (ref 'a str))` does.

A trait signature owns its lifetimes.

The compiler adds the shared lifetime to the trait's declaration, and an impl copies the parameter types exactly, except that a method without a receiver narrows the shared lifetime to the parameters whose borrows reach its result.

An impl for a type that holds a borrow writes that type with its lifetime, as `impl<'a> Finder for Snippet<'a>`, and its methods elide every lifetime Rust elides.

A method with a `(ref self)` or `(mut self)` receiver takes no shared lifetime while only the receiver's borrow reaches its result, because Rust's receiver elision makes the result borrow from the receiver.

When the trait's default body or any impl lets another borrowed argument reach the result, the result shares the lifetime with each parameter whose borrow reaches it, the receiver included.

So `(label (fn ((ref self) (ref str)) (pair self (ref str))))` emits `fn label<'a>(&'a self, _: &'a str) -> (Self, &'a str) where Self: Sized`, and `(stamp! (fn ((mut self) (ref str)) (ref str)))`, whose receiver never reaches its result, emits `fn stamp<'a>(&mut self, _: &'a str) -> &'a str`.

A trait method whose parameters hold no borrow, with `self` counted as holding none, gives each elided borrow of its result `'static` in the trait and in every impl, as a function does: `(badge (fn (int self) (ref str)))` emits `fn badge(_: i64, _: Self) -> &'static str`.

A trait signature cannot name the lifetime that an implementor holds, so an impl for such a type is an error, `L0524`, in each of these cases:

- A borrowed argument that the trait does not write as `self` reaches a result whose only borrow is the implementor's.
- The implementor's borrow reaches a `'static` result.
- A parameter that the trait writes as `self` by value lends its borrow to a result that the trait ties to the reference parameters while no parameter borrows `self`, as `(echo (c name) (:model c))` does for `(echo (fn (self (ref str)) (ref str)))`.

A call lends `self`'s borrow only when the called function's result borrows from that argument, so `(echo (c name) (second c name))` runs when `second` returns only `name`.

A call of a closure or a trait method counts as lending none, and rustc reports what it rejects.

A `match` lends the borrow of the value it checks only through an arm that returns one of its pattern bindings, so `(match r ((car m) name) (bike name))` lends none.

Rust accepts that impl only under a `where Self: 'a` bound, which every generic caller of the method would then have to prove, so the compiler reports the impl and suggests `(ref self)`, whose borrow the result may share.

A parameter such as `(ref self)` beside it lets the result borrow from the by-value `self` too, because both hold the same implementor's lifetime.
