# Kernel forms

## The forms

These forms are the compiler's complete vocabulary. Every other form is a macro or a function from the prelude.

| Form | Shape | Rust | Positions |
|---|---|---|---|
| `fn` | `(fn (parameter...) body...)` | `fn` item, closure, or block | params: binders. body: expressions. |
| `def` | `(def name value)` | `fn`, `const`, `static`, or nothing | name: binder. value: expression. |
| `local` | `(local name value)` | `let` | name: binder. value: expression. |
| `do` | `(do form...)` | block | forms: expressions. At module level: definitions. |
| `if` | `(if test then else)` | `if`/`else` | all: expressions. |
| `type` | `(type name type)` | signature | name: reference to a `def`, or to a macro whose value position expands to a function the macro introduced in this module. type: type. |
| `struct` | `(struct name (field type)...)` or `(struct (name parameter...) (field type)...)` | `struct` | name: type binder. params: type binders. fields: field labels with types. |
| `enum` | `(enum name (rust "Path")? case...)` or `(enum (name parameter...) (rust "Path")? case...)` | `enum`, or the named Rust type | name: type binder. params: type binders. `rust`: an optional Rust path. cases: a name, `(name type...)`, or `(name (struct (field type)...))`. |
| `match` | `(match value (pattern body...)...)` | `match` | value: expression. patterns: a wildcard, a literal, a bare name, `(case pattern...)`, `(case :field pattern...)`, `(type-name pattern...)` or `(type-name :field pattern...)`. arms: a pattern and any number of body forms, read as `do`. |
| `derive` | `(derive type trait...)` | `#[derive(...)]` | type: reference to a `struct` or `enum` of this module. traits: references to traits. |
| `new` | `(new name (field value)...)` or `(new _ base (field value)...)` | struct literal or struct update | name: type, or `_` with a base expression. base: expression. fields: field labels with expressions. A label is a field name or a keyword, as in `(new car (:year 2025))`. |
| `assoc-at` | `(assoc-at value step... item)` | block | value: expression. steps: expressions or field keywords. item: expression. |
| `map-at` | `(map-at operation value argument...)` | method call or block | operation: `get`, `keys`, `vals`, `iter`, `update`, `first` or `second`. value: expression. arguments: expressions. |
| `push-at!` | `(push-at! target item)` | method call | target: expression. item: expression. |
| `set-at!` | `(set-at! place step... item)` | assignment | place: expression. steps: expressions or field keywords. item: expression. |
| `field` | `(field value name)` | `value.name` | value: expression. name: field label. |
| `ref` | `(ref value)` | `&value` | value: expression. |
| `mut` | `(mut place)` | `&mut place` | place: expression. |
| `deref` | `(deref value)` | `*value` | value: expression. |
| `quote` | `(quote form)` | none | form: data. |
| `macro` | `(macro (form) body...)`, the value of a `def` | none | form: binder. body: expressions. |
| `rust` | `(rust "template" type (native name)? (lent view "template")? (target "template")...)` | the inlined template | type: type. native: the name of the template's native, which only the prelude writes, anywhere after the type. lent: a shared borrow type and a Rust template, anywhere after the type. clauses: a type or a trait's name, and a template. |
| `recur` | `(recur argument...)` | `loop` | arguments: expressions. |
| `try` | `(try expression)` | `expression?` | expression: expression. |
| `infer` | `(infer expression)` | a string literal | expression: expression, checked and never run. |
| `rust-trait` | `(rust-trait name "Path" (requires trait...)? (method name type)? (structural key "text"...)? (help "text")? type...)` | trait bound, or a Rust `impl` for a program type when it declares a method | name: type binder. |
| `mismatch-help` | `(mismatch-help expected found "help")` | nothing | expected and found: types. help: a string literal, where `{value}` stands for the labeled value as written. |
| `text-view` | `(text-view lent view "template")` | the filled template, where the compiler places a view | lent and view: types. template: a Rust template, where `{0}` stands for the lent value. |
| `trait` | `(trait name (method type)...)` | `trait` | name: type binder. methods: a name and a function type whose first parameter may be `self`, `(ref self)` or `(mut self)`. |
| `impl` | `(impl trait type (method (parameter...) body...)...)` | `impl` | trait and type: references to a trait and a struct or enum. methods: a name, parameter binders and a body. |
| `rust-type` | `(rust-type name "template" (type "template")...)` or `(rust-type (name parameter...) "template" (type "template")...)` | the filled template | name: type binder. params: type binders. clauses: a type and a template. |
| `use` | `(use module name...)` | path | module: module path. names: binders. |
| `export` | `(export name...)` | `pub` | names: references in every namespace. |

`rust-trait`: methods: a name and a function type whose first parameter may be `self`, `(ref self)` or `(mut self)`.

`rust-trait`: structural: the Rust text of the impl the compiler writes for each struct and enum, under the keys `:struct`, `:field`, `:case`, `:part` and `:bare`.

`rust-trait`: help: the help line a missing implementor shows, which a trait with a second type shows only for an implementor that some row fits.

`rust-trait`: types: types, `(with type type)`, or `(where (param...) type)`.

In type positions, the kernel provides `fn`, `fn-mut`, `fn-once`, `ref`, `mut`, `where`, `with`, `has`, `own`, `_`, and the primitive types `bool char str string unit i8 i16 i32 int i128 isize u8 u16 u32 u64 u128 usize f32 float`. `i64` and `f64` are other names of `int` and `float`.

In expression positions, the kernel provides `ref`, `mut` and `deref`, and the constants `true` and `false`. The constants are kernel constants, not prelude definitions. Macro code and program code then see the same booleans, so `if`, `and` and `or` work in both.

`local` is a kernel form because a macro sees only its own form and cannot bind a name for the forms that follow it in the enclosing body ([RFC 0058](../../rfcs/0058-scoped-let.md)).

`ref`, `mut` and `deref` are kernel forms because a prelude function cannot mark its result as written. The compiler must see the written form to know that the value came from a written borrow or dereference.

`infer` is a kernel form because only the checker knows an expression's inferred type ([RFC 0054](../../rfcs/0054-infer.md)). A prelude macro runs before the checker and sees forms, never types. A prelude function runs in the emitted program, where Rust's `type_name` spells Rust's names, runs its argument, and cannot name a type variable.

`has` is a kernel name in type positions because the prelude cannot define a family of bounds keyed by a field name ([RFC 0077](../../rfcs/0077-generic-field-reads.md)). Only the checker sees every struct of the program and the calls that reach a reader, and the printed bound must paste back into a signature.

`own` is a kernel name in type positions because `str` is the one text type that a program sees, and only the compiler chooses how Rust holds it ([RFC 0078](../../rfcs/0078-one-text-type.md), decision 4). `(own str)` pins the owned representation, Rust's `String`, so a prelude type cannot state it. `own` takes `str` only: any other argument, or a bare `own`, is `L0228`.

`assoc-at` is a kernel form because only the compiler knows a collection's inferred type. A prelude macro cannot choose between a vector and a map, so the `assoc-at` collection rule picks the emitted Rust by type. The rule knows `(vec a)`, `(sorted-map k v)` and `(hash-map k v)`.

`map-at` and `set-at!` are kernel forms for the same reason.

Only the compiler knows a map's key and value types, so one rule picks the emitted Rust for `get`, `keys`, `vals`, `iter`, `update` and `set!` from the inferred map type.

`map-at` also carries `iter`: it accepts a vector, a slice or a map and emits `.iter()`, yielding `(ref a)` for a vector or a slice and `(pair (ref key) (ref value))` for a map.

`get` accepts the same collections: it reads a vector or a slice by an `int` index through `{index? 1}`, so a negative index gives `none`, returning `(option (ref a))`, and it reads a map by key.

A collection whose type is still unknown is a slice for both.

`get` as a value is the slice reader, of type `(fn ((ref (slice a)) int) (option (ref a)))`, as vector `get` was before maps joined it.

A call that passes another collection to such a parameter is a type mismatch whose help names the assumption and suggests a `type` signature for the function.

The prelude cannot express `iter` or `get` as a function, because one signature cannot accept both a slice and a map without an iterable trait, and only the compiler knows the collection's inferred type and the item type to yield.

`first` and `second` take a pair or a slice.

A pair's part reads as a field does, emitting `p.0` or `p.1`, through any number of borrows.

An owned pair gives the part itself and moves only that part, as Rust's partial move does: `(first p)` and then `(second p)` check, and a later use of the moved part or of the whole pair is a use after move, `L0501`, which names the part as `(first p)`.

A borrowed pair gives a borrow of the part, or a copy of a small Copy part, as a struct field read does.

A part of a `mut` pair is a place, as a struct field is, so `(push! (second p) "x")` with `p : (mut (pair int string))` emits `p.1.push_str("x")`.

The `first` and `second` macros pass their slice reader, `slice-first` or `slice-second`, as the form's last argument, and the form calls it on any value that is not a pair. So a slice, or a value whose type is still unknown, gives `(option (ref a))` and emits `.first()` or `.get(1)` from the prelude's own template.

A function that reads a parameter this way and receives a pair gets the help that names the assumption, as for `get`.

`first` and `second` as values are those slice readers.

The prelude cannot express them as functions: one signature cannot return the part itself for a pair and an `option` of a borrow for a slice, a template clause must pass its argument as the template passes it, and a `{&0}` argument, the only placeholder that leaves a vector unmoved, hides the move of a pair from the ownership check.

The prelude macros expand to these forms, and the collection rules for `assoc-at`, `map-at` and `set-at!` share the map type test.

`assoc-at` and `set-at!` write their steps inline: the first argument is the collection or place, the last is the item, and the arguments between them are the path, so `(set-at! grid 2 3 9)` stores `9` at row 2, column 3.

A keyword is a field step, so `(set-at! garage :bays 0 :make "Nissan")` stores a field of an element. [Moves and updates](moves-and-updates.md) states the order of the steps.

Each argument is one form, so a key that is a call is written as itself, as in `(assoc-at m (key-of user) 2)` ([RFC 0087](../../rfcs/0087-assignment-form.md)).

`set-at!` with no steps, `(set-at! place value)`, assigns the whole place.

It is part of the kernel form because only an assignment statement ends the borrows that the old value held, and the checker must know which forms are assignments.

A prelude `rust` template cannot state that fact: its body is text that the checker does not read, and a call that passes the place to a `mut` parameter, or replaces it with `std::mem::replace`, leaves the old value's borrows alive in Rust, so no signature a template can write describes an assignment.

Only an owned local assigned whole, emitted as `x = value`, ends them.

A field, an element and a place reached through a `mut` reference are written in part, and keep the borrows that their earlier values held ([RFC 0087](../../rfcs/0087-assignment-form.md)).

`push-at!` is a kernel form because only the compiler knows the target's inferred type.

`push!` expands to it.

It adds an item to a vector, emitting `.push(item)`, or to a `string`: a `char` emits `.push(c)`, and any other item is a `(ref str)` and emits `.push_str(text)`.

A target whose type is still unknown is a vector, and a call that passes another collection to such a parameter is a type mismatch whose help names the push, whichever form or macro writes it, and suggests a `type` signature for the function.

Rust has no trait method that covers `Vec::push`, `String::push` and `String::push_str`, so a trait would not give `push!` one template.

`mismatch-help` is a kernel form because only the checker sees a mismatch's expected and found types, and a prelude macro has no way to hand a fact to the checker: it runs before the checker, and its module notes reach only macros and the formatter.

`(mismatch-help expected found "help")` adds the help to an `L0401` whose resolved expected type is `expected` and whose found type is `found`, comparing types, never names, with `{value}` standing for the labeled value as the user wrote it.

The help gives way to any help the checker gives the error itself, such as the literal-default help that suggests a `type` signature, so an error shows one help.

A row holds for the whole program once its module loads, wherever the error is, so a library's row changes the errors of every program that uses the library.

A program holds one row for each pair of types: a second row for the same pair, the prelude's rows included, is `L0468`.

Only `{value}` in the help is replaced.

When the labeled value is a list that a macro wrote inside its output, as `(-> "pear" byte-count twice)` writes `(byte-count "pear")`, the label falls on the whole macro call, which is not the value, so the row adds no help.

The prelude states one such help, beside `convert`: an `int` expected where a `usize` is found suggests `(convert value)`.

`text-view` is a kernel form because only the compiler knows where a program needs a view of lent text, and it must learn which Rust views which type without knowing a prelude name ([RFC 0078](../../rfcs/0078-one-text-type.md), decision 16).

The prelude could write each template as a `rust` definition, but the compiler would then find it only by its name or by searching signatures.

`(text-view lent view "template")` states that a value of type `lent` is viewed as `view` by the template, which the compiler places as a call of `(rust "template" (fn (lent) view))`, so the loan rule reads the view's tie from that scheme.

A `match` whose arms hold text literals views a scrutinee of owned or lent text through the row for `(ref (own str))`, `{&0}.as_str()`.

A program holds one row for each lent type, and the prelude's row counts, so a second row for a type is `L0470`.

The prelude also views an `option` and an `iterator` of lent text, by `{0}.map(String::as_str)`.

The prelude views an `option` and an `iterator` of `(ref (ref str))` too, by `{0}.copied()`.

A row over generic text, `(text-view (where ((a readable-text)) (ref a)) (ref str) "{&0}.as_ref()")`, views an element that a function reads as [generic text](text.md#the-elements-of-a-collection-parameter). Its bounds are the ones that the compiler writes on the type parameter.

A lent type is a `(ref (own str))` or a `(ref a)` over a type variable of the row's `where`, alone or as the one type argument of a type, or a type whose one type argument is a `(ref (ref str))`. Any other lent type would never take effect and is `L0471`.

## Why `rust` has a `lent` clause

`lent` belongs to the `rust` kernel form because only the compiler knows the type of the parameter that a new value is lent to, after mode inference chooses `&[T]` for it ([RFC 0107](../../rfcs/0107-lent-rendering.md)).

A prelude macro sees the elements of `(vec 1 2)` and not the call around it, and a prelude function would take the vector already built.

[Lent rendering](rust-templates.md#lent-rendering) gives the clause's rules.

## Why `derive` is a kernel form

- `derive` is a kernel form, because the prelude cannot add attributes to an emitted struct.

## Why `recur` is a kernel form

- `recur` is a kernel form, because the prelude cannot make a function jump back to its start.

## Why `enum` and `match` are kernel forms

`enum` is a kernel form, because only the compiler can create a Rust type and its case bindings. The prelude cannot express a sum type, and a macro cannot register cases for construction or traits.

`match` is a kernel form, because only the compiler can bind a payload without a clone. A prelude function receives an enum as an opaque value, so it cannot take a case apart or choose an arm. A macro could expand to a Rust `match`, but it could not bind a borrowed payload without writing a clone.

## Why `try` is a kernel form

`try` is a kernel form, because a prelude function cannot leave its caller early.

## Why `trait` and `impl` are kernel forms

`trait` and `impl` are kernel forms. A macro returns a form and cannot emit a Rust `trait` or `impl` item, and only the compiler can add a trait and its implementors to the trait table. A method call needs no kernel form: each method is an ordinary generic function, so the existing call, inference and emission paths handle it.

A method of a Rust trait needs no kernel form beyond the `impl` item it lets the program write. The prelude states the method's name and signature, and the compiler reads them from the trait's binding, so no Rust fact about the trait is restated in Rust. The `display` form is a prelude macro over `impl`, because a macro returns a form and cannot emit the Rust `impl` item itself.

## Why lifetimes need no kernel form

`ref`, `mut`, `where`, `struct` and `enum` gained a lifetime position or binder, so this milestone needs no kernel form. A macro cannot add a lifetime to a function's emitted signature or to a struct's generic list, because the compiler builds both from the inferred type rather than from a form a macro returns.
