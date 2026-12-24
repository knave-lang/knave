# Enums

## Define and construct an enum

Programs write enums with the prelude's `defenum`, which expands to the kernel's `enum`, as `defstruct` expands to `struct`.

Each member of an enum is a case, which the emitted Rust writes as a variant.

A case is a bare name, `(name type ...)` with positional payloads, or `(name :field type ...)` with named fields.

A case whose second item is a keyword holds `:field type` pairs, and any other case's items are types, so a mix is `L0348`.

A generic enum puts its parameters on its name, as `(defenum (pair-of a) (both a a) neither)`.

A docstring is the first form after the name.

`enum` writes named fields as `(name (struct (field type)...))`, and within one case the payload is either types or one `struct` body. `defenum` rejects that spelling, `L0347`. A case that is not a name or a list headed by a name is `L0346`, and a field with no type is `L0349`.

An optional `(rust "Path")` as the first form after the name makes the enum name a Rust type, such as `(defenum (option value) (rust "Option" bare) (some value) none)`.

The clause holds one string, a Rust path, or a type template when the string holds a brace, as a placeholder such as `{0}` does, so a misspelled placeholder or a stray brace gets the checks of a `deftype` template.

An optional word `bare` after a path says the cases are in Rust's prelude.

Only in that position does `(rust "...")` mean the clause.

The compiler appends the enum's type parameters to a path, so `(option int)` emits `Option<i64>`.

Such an enum emits no Rust definition.

A construction or pattern emits the path, then `::`, then the case's Rust name, as `(option/some x)` emits `Option::Some(x)` and the pattern `none` emits `Option::None`.

A `bare` enum emits the case's Rust name alone, as `(option/some x)` emits `Some(x)` and the pattern `none` emits `None`.

The compiler reads `bare` from the clause; it does not name Rust's prelude types or cases itself.

The enum reads as a `deftype` in its emitted Rust, its traits, its size, its display in diagnostics and `types`, and `try`.

Its traits come from the entries of Rust traits only, with no inferred traits and no `derive`; a `derive` of it is an error, `L0435`.

A template clause fills its placeholders from the enum's type arguments and from the case's payload.

Such an enum has exactly one case, with one positional payload part per placeholder; otherwise the compiler reports `L0438`.

The type emits the template filled with the type arguments, so `(pair usize string)` emits `(usize, String)`.

A construction and a pattern emit the template filled with the payload in order, so `(pair i x)` emits `(i, x)` and the pattern `(pair index line)` emits `(index, line)`.

```lisp
(defenum shape
  "A shape."
  (circle float)
  (rect float float)
  (labeled :text string :size float)
  point)
```

A construction is qualified.

`(shape/circle 1.0)` constructs a payload case, and `shape/point` is the value of a case with no payload.

A case with a struct payload takes one positional item per field, in field order, as `(shape/labeled (str "box") 2.0)`, or `:field item` pairs that name every field, in any order, as `(shape/labeled :size 2.0 :text (str "box"))`.

Both emit a struct literal, and the literal keeps the written order, because Rust runs its fields in that order.

On such a case a keyword argument is always a label, so a left-out field is `L0409`, an unknown field `L0408`, a repeated field `L0454`, and a call that holds a keyword outside a pair `L0338`, as `(shape/labeled "box" :size 2.0)` and `(act/named :name)` are.

A field reader goes after its label: `(act/named :reader :name)`.

On a positional case a call with one argument per payload stays positional and a keyword stays a value, so `(act/by :name)` passes the reader.

A keyword whose payload type is known and is not a function type is `L0460`, as `(shape/pairs :a 1.0)` and `(shape/circle :radius)` are, and a payload whose type is still a type parameter where the call is checked, as in `(some :name)` with no expected type, takes the reader.

`:label value` pairs in a call of any other length are `L0460`, the error of the same mistake in a pattern, as `(shape/circle :radius 1.0)` and `(shape/dot :radius 1.0)` are, and any other wrong count is `L0402`.

Using a payload constructor as a value is an error.

`(export shape)` exports the enum and every constructor it defines.

The prelude defines `ok` and `err` as macros over `result/ok` and `result/err`, and `some` as a macro over `option/some`, so a program writes `(ok value)`, `(err error)` and `(some value)`.

`none` is the `option/none` value.

An enum gets the traits of a struct under [Written traits](structs.md#written-traits), with its payloads in place of fields.

Each structural trait that all payloads support is inferred, and `copy` is inferred when nothing changes the enum in place.

A function type in a payload type, directly or inside another type such as `(vec (fn () int))`, allows `clone` and `copy`, and blocks comparison, hashing and `show`, because Rust compares function pointers unreliably and a function has no printed form.

A written `derive` is exact, and an order follows the declared case order.

A blocked trait names the case whose payload blocks it.

`(cases light)` lists every case of an enum in declaration order, as a `(ref (slice light))`.

It emits `&[Light::Red, Light::Green]`, which allocates nothing and which a function can return.

The template that `cases` writes ends in `as &[_]`, which makes the array a slice in Rust too, so `(prn (cases light))` passes on `&[Light::Red, Light::Green] as &[_]`.

The compiler leaves the cast out only where the code around it surely makes the array a slice: where Rust expects a type at the exact place of the array, and that type is itself a borrowed slice, `(ref (slice t))`.

Such a place is the result of a function, a branch or a part of that result, a `let` whose emitted Rust has a type, and an argument or a field whose declared type has no type variables.

The cast stays for every other expected type, such as an opaque `(rust "impl std::io::Read")`, because Rust turns an array into a slice only for a slice.

For an argument, the call must name a global definition or a constructor.

A call through a local, a branch, a closure, a function parameter or a field keeps the cast, because the function behind it can be generic.

A receiver that is a borrowed slice loses its cast and its `&` before a method that the compiler knows to borrow its receiver: `contains`, `first`, `get`, `is_empty`, `iter`, `join`, `last`, `len` or `windows`.

So `(len (cases light))` emits `[Light::Red, Light::Green].len()`.

It keeps both before every other method, because a method such as `max` or `into_iter` can own its receiver.

The compiler reads the template and not the name `cases`, so every template that is a borrowed array followed by `as &[_]` follows the same rule.

That cast names no item type, so nothing is lost without it.

A cast that names a type stays as written, and a template without a cast stays the array that it writes, with its `&` before every method.

`(collect (copied (cases light)))` gives a vector.

A case with fields is not a value, so an enum that has one is `L0377`, which names the first such case.

`cases` is a prelude macro.

`defenum` stores the name and the cases of each enum as a note in its module's notes, with `add-module-note`.

`cases` takes the note whose name refers to the same binding as its argument, so an enum that a macro introduces never answers for another enum of the same name.

To label the first case with fields where the source writes it, `cases` expands the call that `type-definition-call` returns and takes the `enum` form with the noted name and cases.

If no form matches, the label is at the noted case.

A type with no such note is `L0404`, whose help asks for an enum that a `defenum` defines: a type that is not an enum, or an enum that the kernel's `enum` defines.

The macro leaves that error to the type stage, so a misspelled name is `L0201` with its suggestion, and an enum whose `defenum` failed reports nothing more.

A payload that holds its own enum by value, directly or through another type that stores it by value, is stored in a `Box`.

The compiler boxes the payload position, writes `Box::new` at construction, and a pattern binds the payload as if it were unboxed.

A payload whose cycle passes through a `deftype`, such as `(vec type)`, is not boxed: the compiler does not look through a Rust type.

A written `(box type)` is the exact form and stops inference for that position.

A value cycle adds one box.

`types` prints a line with the inferred boxes for each enum that has one. The line starts with the macro that the program wrote, and spells named fields flat when `defenum` is in that macro's expansion, as in `(defenum tree leaf (node :left (box tree)))`. An `enum` that no macro wrote prints as `enum`. `expand` always prints the kernel form.

A nested pattern at a boxed position emits a guard and a destructuring `let`.

The arm pattern binds the boxed value to a fresh name, as a peeled binding does, and the guard tests the pattern with `matches!`.

The tested pattern writes each binding as `_`, so it tests only the shape; a boxed position inside it binds another fresh name and nests its own `matches!`, and a string literal adds its comparison.

The arm's prologue then destructures the pattern from the peeled value, with `let <pattern> = <value> else { unreachable!() };`, or a plain `let` when the pattern is sure.

A pattern at a boxed position that is a binding or `_` keeps the peel instead.

Where the matched value or a value around the part has a destructor, the fresh names of a boxed value and of a string literal bind by `ref`, because Rust moves nothing out of such a value, and the `let` destructures through that borrow.

rustc counts a guarded arm as covering nothing. The type stage records whether the arms without a guard cover every value, and the emitter adds a last `_ => unreachable!()` arm only when they do not.

Some recursive types still fail. A recursive struct, and a recursive enum whose cycle passes through a `deftype` that holds its argument by value, reach rustc, which reports an infinite type as `L0604`. An enum whose type parameter is used only inside references to the enum itself, at any depth, is an error, `L0439`.
