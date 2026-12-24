# Structs

## Constructors

Programs write structs with the prelude's `defstruct`, which takes flat fields.

`(defstruct point :x float :y float)` declares each field as a keyword followed by one type form, so `:tags (vec str)` is one field.

It expands to the kernel `struct` form and defines one constructor, `->point`.

A field keyword whose name ends with `:` is `L0332`.

`(defstruct user :name str :email: str)` gets help that writes `:email`, and a keyword made only of `:` characters, such as `::`, gets help that asks for a name.

The constructor `->point` is a macro, and it reads a call in this order:

1. `:field value` pairs are a call by name, and a keyword argument is always a label.

   `(->point :y 2.0 :x 1.0)` expands to `(new point (:y 2.0) (:x 1.0))`, in the order written, with the defaults of the omitted fields.

   `new` reports an unknown key in the user's spelling with the closest field, as `(->car :mak "Nissan")` suggests `:make`, a repeated key, or the missing fields that have no default.

   With `(defstruct sorter :key (fn ((ref user)) (ref str)) :label str)`, `(->sorter :key :name :label "by name")` passes the `:name` reader after its label, and `(->sorter :name "by name")` is the error that `sorter` has no field `:name`.

2. Any other call that holds a keyword is `L0338`, with the label on the first argument that no pair holds, as in `(->point 1 :y 2)`, `(->point :x)` and `(->wrapper :name)`.
3. Any other call with exactly one argument per field is positional. `(->point 1.0 2.0)` calls a positional function that `defstruct` defines under a hygienic name, which no source code can refer to. It emits as `make_point(1.0, 2.0)`. Any other call is an error that names the field count.

In value position, `->point` expands to the positional function, so `(let (build ->point) ...)` emits `let build = make_point;`. A program may define its own `make-point`, because no source name refers to the positional function.

A `defstruct` may end with one `(defaults :field value ...)` clause, recognized by its `defaults` head, in a place where a field keyword would go.

Each key names a declared field at most once.

`(defstruct user :name str :email str :admin? bool (defaults :admin? false))` lets a call by name omit `:admin?`, and `(->user :name "ana" :email "ana@example.org")` expands to `(new user (:name "ana") (:email "ana@example.org") (admin? false))`, which emits `User { name: "ana", email: "ana@example.org", is_admin: false }`.

The default is inlined at each construction that omits it, so it takes its field's type there, and a default such as `(vec)` builds a new value at each construction.

A default cannot refer to other fields.

A positional call and `->user` in value position still take every field.

## Field keywords

A keyword reads a field.

A list whose head is a keyword and that has one argument expands to the kernel `field` form: `(:x origin)` is `(field origin x)`, and it borrows, moves and reports an unknown field exactly as that form does.

A read through a written `deref` emits no `*`, because a Rust field access dereferences by itself, so `(:year (deref c))` emits `c.year`.

A keyword in value position expands to a closure that reads the field, so `(map (iter points) :x)` emits `points.iter().map(|value: &Point| value.x)`.

Each such closure is typed where it is used.

A keyword call with no value or with more than one value is an error. `local`, `def`, `fn` parameters and patterns reject a keyword as a name, except that a keyword in a struct or case pattern labels a field. The rule runs on the expanded program, so a macro receives a keyword unchanged, as `defstruct` does.

A field label in `new` may be written as a keyword, so a macro passes the user's spelling through, as `assoc` and `->car` do. An unknown field then reports and suggests the field as a keyword, as `(assoc leaf :yer 2025)` suggests `:year`.

A field read names its struct only through the value's type.

When that type is still unknown, the read finds the struct by the field's name: one struct that declares the field fixes the type, none is `L0408`, `` no struct has a field `:size` ``, with the closest field that some struct declares, and an integer or float literal that nothing has fixed is `L0410`, `` `int` has no fields ``, before any struct counts.

When two or more structs share the field name, the read gives the value's type a field bound instead, so `(defn hello (x) (str "hello " (:name x)))` accepts every struct with a `:name`.

Once the calls are known, the structs that reach the function are the structs of its calls, its function values and the generic callers that pass the value on.

A function that one struct reaches, at any type arguments, takes that struct as if no other struct declared the field, and emits no trait.

Two or more structs that reach it must read the field as one type, and the function is then checked as if its signature wrote that bound, as `(type hello (where ((a (has :name (ref str)))) (fn ((ref a)) string)))` does.

Structs that reach it and read the field as different types are `L0407`, whose note names each struct and its read.

A function that no call reaches prints the bound with a type variable, as `(has :name b)`, and emits no Rust.

A signature may also name the struct, as `(type volume (fn ((ref cube)) int))` gives, or write the bound.

The bound holds for every struct whose field `:name` reads as the written type, where the type is written as the field is declared, so `string` stands for a `(ref string)` read.

Each call must pass such a struct, else `L0404` says what the struct reads and what the bound reads, as `` `user` reads `:n` as `(option int)`, but the `has` bound reads it as `(ref str)` ``, and a bound on a field that only one struct declares is `L0420`.

The function emits one Rust trait for the field, `trait HasName { fn name(&self) -> &str; }`, in a module `field_traits` at the crate root, with an impl beside each struct that reaches it and one for a shared or mutable reference to any type that has the field, and reads `field_traits::HasName::name(x)`.

A reader in another module names the trait `crate::field_traits::HasName`, which makes the module `pub`.

When every such struct is Copy, the owner is also `Copy`.

The function may only read the field. `L0427` reports a function in each of these cases:

- It changes the field.
- It moves a value that is not Copy.
- It lets a borrow of the field leave the function.
- It reads a function field.
- It is called and writes the read with a type variable.
- It is reached by structs that read the field as different types.
- It is reached by a struct with an open type argument.
- It reads the field as another `has` bound does not.
- Its trait or getter takes a name the program uses.

An inferred bound does not refuse a move: the function then takes the value itself, as `(fn (a) ...)`, and a caller that holds only a borrow of it reports `L0503`.

An inferred bound that the function cannot keep for another of these causes is `L0407`, whose note gives the cause and, once the read has settled, the inferred bound.

A body that fixes the owner to a struct whose read differs from how the body uses it is `L0401`, as with one struct.

The expander carries keyword reads because a prelude macro per field would clash between two structs that share a field name.

## Ownership

## Inferred traits

A struct implements `clone`, `partial-eq`, `eq` and `hash` when all its field types do, and the emitted struct derives them.

The compiler does not infer `debug`, because nothing in the language prints with Rust's `Debug`; a written `derive` still lists it for interop.

It implements `show` when all its field types do, through `show`'s `structural` clause.

It implements `copy` too when all its field types are Copy and the program never changes it in place.

A function type in a field type, directly or inside another type such as `(option (fn () car))`, allows `clone` and `copy`, and a written `debug`, because it emits as a `fn` pointer, and blocks comparison, hashing and `show`, because Rust compares function pointers unreliably and a function has no printed form.

The rest of the field type still needs each trait, so `(pair (fn () int) badge)` derives `clone` only when `badge` does.

The compiler fixes these Rust derive names, and it also infers every trait whose `deftrait` holds a `structural` clause, for every struct and enum whose field types implement it, with each type parameter bounded by the trait.

A function type blocks such a trait.

Only the compiler can infer it, because only the compiler knows a struct's fields and whether each field's type implements the trait.

It emits the impl from the clause's templates, and only for a type whose impl a reached use needs, directly or through a field or an implementor's bound, so a program that never uses the trait on a type emits no impl for it.

A written `impl` of such a trait replaces the inferred impl for every instance of the type's head and leaves its other traits inferred.

A written `(derive point clone debug)` lists a struct's traits exactly and turns inference off for it.

It may list a trait with a `structural` clause, and then emits that trait's impl from the template rather than a `#[derive]` name.

`L0422`'s help lists those traits, read from the prelude's and the program's bindings, after the derivable Rust traits.

A listed trait brings the traits Rust requires of it: `copy` brings `clone`, `eq` and `partial-ord` bring `partial-eq`, and `ord` brings `eq` and `partial-ord`.

`derive` is a kernel form, because the prelude cannot add attributes to an emitted struct.

The program changes a struct in place when a `mut` borrow takes a value of the struct or a place that reads one of its fields, or when a written type is `(mut s)`.

A `set!` of a whole local replaces its value and changes no struct in place, and a `set!` of a field changes each struct on the field's path.

## Written traits

Every struct implements each of `clone`, `partial-eq`, `eq`, `hash` and `show` that all its field types implement.

`show` is inferred through its `structural` clause.

If a struct's fields are all Copy and the program never changes the struct in place, the struct is `copy`.

The program changes a struct in place when a `mut` parameter receives it or one of its fields changes.

A `set!` of a whole local or `loop` binder replaces its value, so a struct that is set and then passed to `recur` stays `copy`.

A `set!` of a field changes each struct on the field's path, so `(set! (:size (:badge lot)) 3)` changes both `garage` and `badge`.

- `(derive name trait...)` lists a struct's traits exactly and turns inference off for that struct.
- A written list can add `partial-ord`, `ord` or `default`, drop an inferred trait, or pin the set.
- A listed trait brings the traits Rust requires of it. `ord` brings `partial-ord`, `eq` and `partial-eq`.
- If a field blocks a listed trait, the `derive` form is an error.
- The compiler reports a missing trait at its use and names the field or `derive` form that blocks it.
- `prn` and `pr-str` print a value's printed form through `show`, which a struct implements when its field types do. `println` keeps printing user-facing text.
- The signature command also prints each struct's inferred `derive` form.

## Why some traits are inferred

Python, Clojure and Kotlin give records equality and printing by default. An order or a default picks a meaning, so the program writes it. A struct that the program changes is never copied, so a change cannot land on a copy.
