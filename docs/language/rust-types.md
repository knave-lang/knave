# Rust types

## Name a Rust type or a Rust trait

A program names a Rust type with the prelude's `deftype` and a Rust trait with the prelude's `deftrait`.

Each takes a `(rust "Path")` clause right after the name or the docstring, and other forms may follow the clause.

After it, `deftype` takes `(type "template")` clauses and `(format debug)`.

`deftrait` takes the types that implement the trait, each a type, a `(with type type)` or a `where` around one, and the clauses `requires`, `includes`, `method`, `structural`, `help` and `associated`.

[Traits](traits.md) describes `method` and `help`, and the rest of this section describes the other forms.

No type is a string, so a method named `rust` stays a method.

After the clause, `deftrait` reads a two-item entry whose second item is a `fn` or `where` type as a method written in the wrong spelling, `L0343`, so a Rust trait cannot list an implementor of that shape, such as `(box (fn (int) int))`.

| Mistake | Report |
| --- | --- |
| `(deftype meters f64)`, a `deftype` without the clause | `L0345` |
| `(deftrait number i8 i16)`, a method that is not a name and a type, or a `(method name type)` entry without the clause | `L0342` |
| `(deftrait number (rust "Copy") (area (fn ((ref self)) float)))`, a method that is not written `(method name type)` | `L0343` |
| `(deftrait number i8 (rust "Copy"))`, a clause in a later place | `L0340` |
| `(rust "Copy" "Clone")`, a clause of two strings, or a `defenum` clause other than `(rust "Path")` or `(rust "Path" bare)` | `L0341` |
| `(deftrait (number (clone)) (rust "Copy") i8)`, supertraits on a Rust trait | `L0344` |
| a name that is not a symbol | `L0339` |

`deftype` binds a type name to a Rust type.

`{0}` in the template is the first type parameter in the head, as `{0}` in a `rust` template is the first argument.

A parameter that may be unsized is written `(name unsized)`, as `(deftype (box (item unsized)) (rust "Box<{0}>"))` does.

The mark says that the type accepts its argument behind a pointer, so a field's view in that position keeps its view instead of becoming a borrow.

A program's own `Rc` or `Arc` type marks its parameter the same way that `box` does.

The parameter that holds the item type of an iterator is written `(name yielded)`, as `(deftype (iterator (item yielded)) (rust "impl Iterator<Item = {0}>"))` does.

The mark says that the type is a lazy pipeline that yields that parameter, so a value of the type runs once, and a second use of it reports `L0501` with the help to `collect` it.

A program's own type with the mark is a pipeline by the same rule. The compiler reads the mark and never the template, so a type without the mark is no pipeline, whatever its template spells.

One parameter at most takes the `yielded` mark: a second one is `L0210`.

A word that is no mark, as in `(item yeilded)`, is read as a trait that the parameter requires.

A `deftype` may also list clauses after its `rust` clause.

A clause is a type and a template, and it applies when the type's first argument equals the clause's type.

Every other argument uses the template of the `rust` clause.

A `deftype` with such clauses takes exactly one type parameter, so a clause template may name it as `{0}` and names no other placeholder, `L0225`.

A `deftype` may write `(format debug)` after its `rust` clause, anywhere among its other clauses.

A `{format N}` placeholder in a `rust` template then writes `{:?}` for an argument of that type, through any number of references, and `{}` for every other argument.

The print forms write `{format N}` in their format strings, so a value of a prelude type that writes the clause, such as `duration`, prints with Rust's `Debug`.

A printed part also takes the prelude's `printable`, which a program cannot extend, so a program's own type that writes `(format debug)` prints with `{:?}` only through a `rust` template the program writes, and a print form refuses it as `L0404` unless it implements `display`.

`debug` is the only format a `deftype` names: any other word is `L0210`.

A `rust-type` may write `(drop none)` after its template, anywhere among its clauses, a `deftype` may write it after its `(rust ...)` clause, and an `enum` or a `defenum` may write it inside its `(rust ...)` clause, after the string and `bare`.

The clause states that the Rust type adds no drop of its own: it has no `Drop`, or its `Drop` never reads its type arguments.

Only the prelude writes it, for a type whose Rust drop the test `each_drop_none_row_has_a_rustc_probe` checks.

In any other module the clause is `L0264`, because the compiler cannot see what a program's Rust type does when dropped.

Any word but `none` is `L0210`.

```lisp
(deftype (boxed item) (rust "Box<{0}>"))
(def box-new (rust "Box::new({0})" (where (a) (fn (a) (boxed a)))))

(deftype (non-zero n)
  (rust "std::num::NonZero<{0}>")
  (u8 "std::num::NonZeroU8"))
```

`deftype` expands to the kernel's `rust-type`, and `deftrait` with a `rust` clause to the kernel's `rust-trait`.

Naming a Rust type needs a kernel form, because only `struct` creates a type, and it cannot name a type that Rust defines.

A template that starts with `impl ` is opaque.

A closure parameter or a `let` writes an opaque type as `_`.

A `const`, a `static` or a function-type parameter cannot hold one, and rustc reports it.

A struct whose Rust name equals the first name in a used Rust type's template is a name collision.

A `deftrait` with a `rust` clause states the traits Rust requires of it in a `(requires trait ...)` clause, such as `(deftrait ord (rust "Ord") (requires eq partial-ord) ...)`.

A bound on the trait meets each of them, and an `impl` for a program type must meet them too, `L0446`.

A trait that requires itself, directly or through another trait, is `L0465` at the requirement that closes the cycle.

An empty `(requires)` or a second `requires` clause is `L0210`.

A `deftrait` with a `rust` clause may name one other trait in an `(includes trait)` clause, as `(deftrait printable (rust "std::fmt::Display") (includes display) duration)` does. The clause has two effects:

- Every implementor of the included trait implements this trait too, beside the rows this trait lists, including the program's own implementors. So every `display` type, a program's `(display type ...)` types among them, is `printable`, and so is `duration`.
- A function generic over this trait takes the included trait instead: when the checker generalizes a bound on this trait into a signature, the bound names the included trait, because the two traits bind one Rust trait and Rust's bound takes only the included trait's types.

  The prelude does not export `printable`, so no program writes it in a signature.

  So `(defn show (x) (println x))` infers `(where ((a display)) (fn (a) unit))`, and a function generic over `printable` takes only `display` types: a duration reaches a printed part only at a concrete call.

Several traits may include one trait, so a program's own trait that includes `display` leaves `printable` intact.

An included trait may include another in turn: the chain reaches the innermost trait, whose implementors every trait of the chain takes, and which a function generic over any trait of the chain takes.

The included trait must bind the same Rust trait, `L0366`, and the two traits then raise no `L0217`.

An `(includes)` without one trait, or a second `includes` clause, is `L0210`.

Every diagnostic that names a bound on a trait that includes another names the innermost included trait instead, with that trait's help, because a program can write only that trait.

When the bound came from generalizing over the including trait and the type implements the including trait, the diagnostic also shows the including trait's own `help` clause, if it states one: `printable`'s says that a generic function prints only `display` types.

An implementor of a Rust trait can take type parameters from a `where`.

`(where ((a shown)) (ref a))` implements the trait for a reference to any type that implements it.

An entry `(with type type)` gives the trait's second type: `(with string str)` means `String: PartialEq<str>`.

A type parameter alone cannot be an implementor, because it would match every type.

A struct or an enum of the program, alone or inside another type as in `(ref point)`, can appear in an implementor only for a trait its emitted `derive` lists.

Any other is `L0421`.

A Rust impl that holds whatever the inner type is, such as the `IntoIterator` impl of a vector, is written with a type parameter, as in `(where (a) (vec a))`.

A `deftrait` path that holds `{0}` is a Rust `where` predicate, not a trait path.

`(deftrait step (rust "std::ops::Range<{0}>: Iterator<Item = {0}>") i64 ...)` makes a bound `(n step)` emit `where std::ops::Range<N>: Iterator<Item = N>` on the function, with the type parameter in place of `{0}`.

A generic caller inherits the bound.

The predicate reaches function items only, not trait or impl methods.

A `deftrait` with a `rust` clause may hold a `structural` clause: keyword and string pairs that state, as Rust text, the impl of the trait for a struct or an enum.

A struct fills `:struct`, and each of its fields fills `:field`.

A case with a payload fills `:case`, and each payload fills `:part`, as does each field of a struct payload, because `show` prints a case by position, which still builds an equal value.

A case without a payload fills `:bare`.

The placeholders are:

| Placeholder | Meaning | Keys |
|---|---|---|
| `{0}`, `{1}`, ... | the method's parameters, the receiver first | `:struct`, `:case`, `:bare` |
| `{name}` | the struct's name, or the case's qualified name such as `tree/node`, escaped for a Rust string literal | `:struct`, `:case`, `:bare` |
| `{parts}` | each field filled into `:field`, or each payload filled into `:part`, in declared order | `:struct`, `:case` |
| `{field}` | the field's name | `:field` |
| `{value}` | a borrow of the field or payload. The `Box` a recursive enum adds is borrowed through, because the source never writes it | `:field`, `:part` |

`{{` and `}}` write a literal brace.

The clause needs exactly one `method`, whose first parameter is `(ref self)`, because the impl has one body.

A clause on a trait that `derive` writes, such as `std::clone::Clone`, or on a Rust trait that another `deftrait` binds, whatever its spelling, is an error, because a type would get two impls of one Rust trait.

A missing, unknown or repeated key, a key without a string, and a placeholder its key cannot fill are errors too, all `L0248`.

The `structural` clause is told from an implementor as `(help "text")` is, because no type holds a string.

A `deftrait` with a `rust` clause declares an associated type with `(associated (name owner) "RustName")`, and may declare several. The clause names its one parameter, the implementor, on its name, as a type definition does. Each entry then ends with one `(name type)` clause per associated type, inside a `where` whose parameters the type may use:

```lisp
(deftype parse-int-error (rust "std::num::ParseIntError"))
(deftrait from-str
  (rust "std::str::FromStr")
  (associated (parse-error target) "Err")
  (where () i64 (parse-error parse-int-error)))

(deftrait add
  (rust "std::ops::Add")
  (associated (output left) "Output")
  (where () (with i64 i64) (output i64)))
```

The associated type is a type constructor of one argument, the implementor: `(parse-error int)` is `parse-int-error` wherever it appears, in inference, in diagnostics and in the emitted Rust.

A projection whose argument is not yet known stays a projection until inference learns it.

A projection on a type parameter stays a projection and emits Rust's qualified form with the parameter's bound, so `(output a)` under `(a (add int))` emits `<A as std::ops::Add<i64>>::Output`.

The parameter's `where` must bind the trait.

An entry that leaves out a declared associated type, a clause that names a type the trait does not declare, and a projection on a type that does not implement the trait are errors.

An associated type needs the compiler because only the compiler can replace a projection by its type during inference.
