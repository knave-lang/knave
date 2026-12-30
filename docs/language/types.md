# Types

## Type syntax

Type syntax mirrors value syntax:

| Type | Rust |
|---|---|
| `int` | `i64` |
| `float` | `f64` |
| `(fn (int int) int)` | `fn(i64, i64) -> i64` |
| `(fn-mut (int) int)` | `impl FnMut(i64) -> i64` |
| `(fn-once (int) int)` | `impl FnOnce(i64) -> i64` |
| `(ref str)` | `&str` |
| `(own str)` | `String` |
| `(ref 'a str)` | `&'a str` |
| `(mut point)` | `&mut Point` |
| `(mut 'a point)` | `&'a mut Point` |
| `(pair int string)` | `(i64, String)` |
| `(where ((n number)) (fn (n) n))` | `fn<N: Number>(N) -> N` |
| `(where ((a (has :age int))) (fn ((ref a)) int))` | `fn<A: field_traits::HasAge>(&A) -> i64` |
| `_` | inferred |

`int` and `float` are the default number types ([RFC 0074](../../rfcs/0074-int-and-float.md)). `i64` and `f64` are other names of the same two types, for code where the width is the point. A large collection of small numbers can use `u8`, `u16` or `i32`, and a large collection of floats can use `f32`, to save memory.

The compiler prints a type by its shown name, `int` or `float`, wherever it prints a type: in a diagnostic, an `infer` text, a list of implementors, `knave types` and a doc page's signature.

A name the user wrote prints as written, so a source window, a message that quotes a written name and a doc page's header keep `i64` or `f64` where the program wrote them.

A relayed rustc error keeps Rust's `i64` and `f64`, because its text is Rust.

Text prints as `str` in every representation: a view, owned text and any shared reference to either all print `str` ([RFC 0078](../../rfcs/0078-one-text-type.md), decision 2), so `(infer "pear")` and `(infer (str "a" "b"))` are both `"str"`.

Where one diagnostic names two types from different modules that share a name, it writes each one's module path before the name, as in ``expected `map/point`, found `screen/point` ``. The title, the labels, the notes and the helps of the diagnostic count together. The names of the other types stay bare.

Code that a help tells the user to write, such as a suggested `type` line, carries no module path and does not count as naming a type, because a program cannot write the path.

Where an error sets types side by side and two of them would still print alike, it spells each one's representation as a program writes it, `(own str)` for owned text and `(ref str)` for a view.

Those types are the two sides of an `L0401`, as in ``expected `str`, found `(own str)` ``, the two function types of an `L0507` and of a changed copy's label, the two growing types that an `L0473` note names, and the reads an `L0407` note lists for each struct.

They are also the two reads of a field that an `L0404` compares, and the error types of a `try` that an `L0437` compares.

A reference that writes its lifetime keeps its written form, as in `(ref 'a str)`.

A list of a trait's implementors spells text the same way, so `clone`'s list names `(own str)`, and so does a help that writes a type for the program to use, such as a suggested `type` signature or an owned field type, and so does a `has` bound's read and the type a missing trait's error names, because a written bare `str` states no representation.

Inference erases the shared references around text: where a value meets the type it must fit, a view of text and a view of that view are both `str`, and the rest of the two types still unify.

Each value keeps its reference layers, and the emitted Rust keeps them too, so where two values meet at different layers the compiler still reports `L0401`.

It names both types as the whole fit settled them and spells the two sides apart, as ``expected `(ref str)`, found `(ref (ref str))` ``.

A function type's kind is `fn`, `fn-mut` or `fn-once`.

A written `fn-mut` or `fn-once` is exact, a plain `fn` leaves the kind to inference, and an inferred function never needs a written kind.

Type variables are bound by a `where`, by a `defstruct`'s head or by a `deftype`'s head.

A type definition names its parameters on its name, as `(defstruct (pair a b) :first a :second b)` and `(deftype (boxed item) (rust "Box<{0}>"))` do.

A `where` binds them over what its form holds: a signature's type, an implementor of a Rust trait or a function type.

An unknown type name is an unbound-name error that suggests the closest name.

A lifetime is a symbol that starts with `'`. It is declared beside a type parameter: in a `where` for a function, or in a struct or enum head, as `(defstruct (snippet 'a) :text (ref 'a str))` does. A reference names one as an optional first part: `(ref 'a t)` and `(mut 'a t)`. A written lifetime is exact. An elided reference leaves its lifetime to Rust's elision.

A bound meets every trait its trait requires, transitively, and a `deftrait` with a `rust` clause states those traits in a `(requires trait ...)` clause, as Rust's `Ord: Eq + PartialOrd` does.

So `(a ord)` meets `partial-ord`, `eq` and `partial-eq`, and `(< x y)` and `(= x y)` need no second bound.

A bound names the trait and, optionally, its second type: `(a (partial-eq b))` is Rust's `A: PartialEq<B>`.

The second type must be a type the program knows or a binder of the same `where`, as in `(where ((a (partial-eq b)) b) (fn (a b) bool))`.

A plain bound keeps Rust's default: `(a partial-eq)` is `A: PartialEq<A>`.

So `(a partial-eq)` and `(a (partial-eq a))` are one bound, and each meets a need for the other.

A trait takes a second type exactly when one of the entries of its `deftrait` uses `with`.

A struct or enum whose fields or payloads store a borrow gets one inferred lifetime parameter before its type parameters.

A bare `str` or `(slice a)` written as a field or payload is such a borrow, exactly as `(ref str)` or `(ref (slice a))` is: a bare `str` states no representation, and the compiler holds such text as a view, while Rust cannot store an unsized slice by value.

The same holds for a view in a type argument of a field or payload, so `:models (vec str)` emits `models: Vec<&'a str>` and `(vec "Leaf" "Ariya")` fills it with no allocation.

A function-typed field or payload whose result holds a borrow and whose parameters hold none stores a borrow too, and its result takes the inferred lifetime, because such a function type gives its result nothing to borrow from.

`(defstruct factory :make (fn () car))` emits `make: fn() -> Car<'a>`, and `:order (fn (bool) car)` emits `order: fn(bool) -> Car<'a>`.

The same holds in a type argument, so `:maker (option (fn () car))` emits `maker: Option<fn() -> Car<'a>>`, and in a function type's result, so `:maker (fn () (fn () car))` emits `maker: fn() -> fn() -> Car<'a>`.

A parameter marked unsized in its `deftype` head keeps its view, so a `(box str)` field keeps `Box<str>` and a `(box (vec str))` field keeps `Box<Vec<&'a str>>`, because the mark reaches the box's own argument and not a view deeper inside it.

The source keeps writing the bare type name, and a lifetime written in the head is exact and replaces the inferred one.

A function that returns such a value whose borrowed field or payload holds a borrow of a local gets `L0510`, with a help that names the field and the owned type to declare, `(own str)` for each `str` and `(vec a)` for each `(slice a)`, so a `(vec str)` field gets `(vec (own str))`.

Each type parameter of a struct must appear in a field.

Each parameter of a Rust type must appear in its template.

A type parameter takes no traits, because Rust would demand a type's traits at every use.

A function that needs a trait names it in its own `where`.

A type takes exactly as many arguments as it has parameters.

```lisp
(defstruct (pair a b) :first a :second b)
(type swap (where ((a clone) (b clone)) (fn ((ref (pair a b))) (pair b a))))
```

```lisp
(type add (fn (int int) int))
(defn add (x y) (+ x y))

(type identity (where (a) (fn (a) a)))
(defn identity (x) x)

(type scale (fn (float _) _))
```

Inference is Hindley-Milner with trait bounds.

When a definition is generalized, a two-type bound whose second type is another still-unknown variable unifies the two, so the scheme has one parameter with a plain bound.

A bound whose implementor is known, or holds only literals, and whose second type is still open takes the second type from the trait's one row that fits the implementor, as Rust's inference does: with a row `(with (vec item) item)` and `colors : (vec color)`, `(contains? colors part)` makes `part` a `color`.

When no row fits the implementor, or two or more do, and the open part of the second type is held by a parameter of the function being generalized, the bound is `L0407` on the implementor, which names the parameter and the rows tried and writes the parameter's type in its help.

Rows that fit the implementor but not the known shape of the second type leave the bound to `L0404`.

Top-level functions generalize to Rust generics.

Mutually recursive functions generalize together, so each one declares the type parameters its type mentions.

Local `local` bindings stay monomorphic, because Rust closures cannot be generic.

After inference, a function whose every use outside its own recursive group gives each type parameter the same concrete type emits those types in place of the parameters, as `is_alive(grid: &[Vec<bool>], x: i64, y: i64) -> bool` does.

A function used at two or more types stays generic, and so does a function used at a type that holds another function's type parameter, as `(apply thunk)` inside a generic function is.

A written `type` signature stays exactly as written.

Every type variable of a written `where` must be held, so that a call fixes it.

A variable is held when a parameter or the result names it, when a bound of a held variable fixes it, when it is the `self` of a trait method, because the trait's implementor fixes `self` and `L0456` reports a method that cannot choose one, or when it is a type variable of an `impl`, in that impl's methods, because Rust picks the impl from `Self`.

A bound fixes its argument only when the argument is the trait's own associated type, as in `(where ((c (container item)) item) (fn ((ref c)) int))` for a program `trait`, or a field's type in a `has` bound; the type parameter of a `deftrait`, such as `b` in `(a (add b))`, is not fixed.

A definition with a variable that nothing holds is one `L0407` at the definition that names each such variable, in a program and in a library alike, and its calls and body keep the rest of its signature, so they report nothing more.

A `rust` template, inline or in a `def`, inlines its text, so rustc never sees its binders: it reports only a variable that a bound of a held variable names in its argument, and a variable that its text or a clause's text names, and it keeps its whole signature when it reports neither.

A type parameter satisfies a trait when its `where` names the trait, or when every type its traits allow implements the trait. `(n floating)` therefore satisfies `number` and `display`. The emitted Rust names any such bound that the runtime traits' supertraits do not already give.

## What a program may leave out

Unless a program writes ownership, traits, bounds or loops, the compiler infers them, and a written form is exact.

A `type` signature is exact: a type parameter it declares without `copy` gets no inferred `copy` bound.

A `derive` form lists a type's traits exactly.

A written `ref` or `mut` turns off adjustment for that value, and so does a written `deref` whose result is not a borrow, except where it meets a template's `(ref T)` parameter.
