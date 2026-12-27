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

Once the calls are known, the structs that reach the function are the structs of its calls, its function values and the generic callers that pass the value on. A use inside a function that no call from `main` reaches does not count.

A function that one struct reaches, at any type arguments, takes that struct as if no other struct declared the field, and emits no trait.

When two or more structs reach it and read the field as one type, the function is checked as if its signature wrote that bound, as `(type hello (where ((a (has :name (ref str)))) (fn ((ref a)) string)))` does.

When they read the field as different types, or one has a type argument that its caller leaves generic, the function is checked and emitted once for each struct that reaches it, as [Functions copied for each struct](#functions-copied-for-each-struct) says.

A function that no call reaches prints the bound with a type variable, as `(has :name b)`, and emits no Rust.

A function that no call from `main` reaches decides nothing about another function: not its struct, its copies, its types or its bounds. It sees each function that it calls as that function was before its calls fixed its types. A program without `main` counts each function with no type parameter as reached.

A signature may also name the struct, as `(type volume (fn ((ref cube)) int))` gives, or write the bound.

The bound holds for every struct whose field `:name` reads as the written type, where the type is written as the field is declared, so `string` stands for a `(ref string)` read.

Each call must pass such a struct, else `L0404` says what the struct reads and what the bound reads, as `` `user` reads `:n` as `(option int)`, but the `has` bound reads it as `(ref str)` ``, and a bound on a field that only one struct declares is `L0420`.

The function emits one Rust trait for the field, `trait HasName { fn name(&self) -> &str; }`, in a module `field_traits` at the crate root, with an impl beside each struct that reaches it and one for a shared or mutable reference to any type that has the field, and reads `field_traits::HasName::name(x)`.

A reader in another module names the trait `crate::field_traits::HasName`, which makes the module `pub`.

When every such struct is Copy, the owner is also `Copy`.

A function can also change the field, with `set!`, `push!` or another form that changes a place, and can pass the owner to a function that changes the field. Passing the field to a function that changes its parameter changes the field too, whether or not that parameter has a written type.

**A written `has` bound is an exception to a written signature being exact.** When the body changes the field, the compiler widens the bound from reading the field to changing it, and `(has :age int)` stays the only spelling of the bound.

The widened bound is a second trait, `trait HasAgeMut: HasAge { fn age_mut(&mut self) -> &mut i64; }`, so `(defn birthday! (x) (set! (:age x) (+ (:age x) (:bonus x))))` emits `fn birthday<A: field_traits::HasAgeMut + field_traits::HasBonus>(x: &mut A)`, whose body is `*field_traits::HasAgeMut::age_mut(x) += field_traits::HasBonus::bonus(x)`.

The compiler emits the second trait only when a function that uses the field trait changes the field, and only the structs that reach such a function implement it.

The reading getter of such a field carries `#[allow(dead_code)]`, because a function that only changes the field never calls it.

`knave types` and `infer` print the bound as `(has :age int)`, whether or not the function changes the field.

An argument that reads the owner beside a changed field binds first, as [Order beside a changed field](arguments.md#order-beside-a-changed-field) says.

A call that passes a struct that stores the field as a borrow, such as `:name str`, to a function that changes the field is `L0467` at the argument, because that struct does not own the value. When the function's bound is written, as in `(has :name string)`, such a struct does not meet the bound, and the argument is `L0404`.

`L0427` reports a function with a written bound in each of these cases:

- It changes the field while it holds a borrow of the same value that it still uses.
- It changes the field in a call whose closure must run before a later argument that reads the same value, and the call cannot keep that order.
- It changes the field in an expression that makes a value whose destructor may run, as [Order beside a changed field](arguments.md#order-beside-a-changed-field) says. With no destructor, only a template's unreturned value counts.
- It changes the field, and the field's type holds a borrow, as a struct with a `:name str` field does.
- It changes the field of a value that it takes by `ref`.
- It moves a value that is not Copy.
- It lets a borrow of the field leave the function.
- It reads a function field.
- It is called and writes the read with a type variable.
- It is reached by structs that read the field as different types.
- It is reached by a struct with an open type argument.
- It reads the field as another `has` bound does not.
- Its trait or getter takes a name the program uses.

An inferred bound does not refuse a move: the function then takes the value itself, as `(fn (a) ...)`, and a caller that holds only a borrow of it reports `L0503`.

In the two cases about the structs that reach it, or when it changes the field in one of the first four cases of the list, a function with an inferred bound is copied for each struct. [Functions copied for each struct](#functions-copied-for-each-struct) names the two cases that are `L0407` instead.

An inferred bound that the function cannot keep for another of these causes is `L0407`, whose note gives the cause and, once the read has settled, the inferred bound.

A body that fixes the owner to a struct whose read differs from how the body uses it is `L0401`, as with one struct.

The expander carries keyword reads because a prelude macro per field would clash between two structs that share a field name.

## Functions copied for each struct

With `user` holding `:name str` and `product` holding `:name i32`, `(defn show-name (x) (str (:name x)))` emits `fn show_name_user(x: &User<'_>) -> String` and `fn show_name_product(x: &Product) -> String`, each beside the others where `show-name` stands, and each reads `x.name`. No Rust function named `show_name` remains.

The rule covers a function whose signature is inferred.

A function is copied when the structs that reach it read its field as different types.

It is also copied when two or more structs reach it and one has a type argument that its caller leaves generic, whatever the type of the field. With `(defstruct (boxed a) :title a)` and `film` holding `:title string`, `(defn get (x) (:title x))` reached with `(->boxed v)` from a generic function emits `fn get_boxed_a<A>(x: &Boxed<A>) -> &A` beside `get_film`.

A copy keeps the generics and the bounds that its struct leaves open, and ties the arguments that the call ties. With `(defstruct (duo a b) :x a :y b)`, `(= (:x d) (:y d))` reached with `(->duo v v)` emits `fn same_duo_a_a<A: PartialEq>(d: &Duo<A, A>) -> bool`.

Structs that differ only in the names of their generic arguments share one copy.

A function is also copied when it changes a field in one of the first four cases of the `L0427` list, because the getter of the changing trait borrows the whole value.

A function whose structs agree keeps the field's trait beside it.

When two such functions agree on different types for one field, no one trait serves both, so both are copied, except that a function whose read a written `has` bound also states keeps the trait.

A generic function that passes its parameter to a copied function is copied too, as is every member of a recursive group that holds a copied function.

A call and a function value take the copy for the struct they pass, so `(map (iter cats) show-age)` calls `show_age_cat`.

`(infer show-name)` and `knave types` print the function's one inferred type, as `(where ((a (has :name b)) (b display)) (fn ((ref a)) str))`.

A function that reads one field of a parameter more than once, itself or through the functions that it calls, gets one bound for the field.

Only reads that no one type serves, as when one is cloned and another is passed as a `(ref str)`, keep a bound each.

A type error inside the copies is reported once for each form in the function, with a note that names the structs whose copies fail: `` `show-name` is called with `badge` and `medal`, whose `:name` reads as `(fn () int)` ``.

The note names a read only when the form that fails depends on that read alone, and names only the structs otherwise.

A type error that the function's own types already give, as in `(count 3)`, carries no note.

A copy that calls a failed copy, directly or through other copies, reports nothing.

A copy of the same function for a struct whose copies all check still reports its own errors.

An ownership error in a copy, such as `L0501`, carries no note yet, nor does an error that rustc reports in a copy. When two copies give the same such error, it is reported once.

Every copy takes its parameters as the function's own body does, by borrow, by change or by value.

A copy returns a borrow that its struct stores with the lifetime that the struct holds. With `user` holding `:name str`, `(defn name-of (x) (:name x))` emits `fn name_of_user<'a>(x: &User<'a>) -> &'a str`, so a function may return `(name-of u)` for its own local `u`.

A borrow of a field that the struct owns, as a `string`, is a borrow of the parameter, so the same return is `L0510`.

A copy's Rust name is the function's name and the struct's, with the struct's type arguments, as `size_boxed_int` for `(boxed int)`. Generic arguments are spelled `a`, `b` and so on, in order of first appearance.

Copies of one function whose names spell alike take a number each, as `size_boxed_int_1` and `size_boxed_int_2`, and a copy whose name the program uses takes the next free number.

Structs whose reads differ are still `L0407` at the read in these two cases:

- When a struct reaches the function as a borrow inside another type, as in `(vec (ref user))`, the note names each struct and its read.
- When a struct reaches it with a type argument that nothing fixes, as in `(->box none)`, the note says that such a struct reaches the `has` bound, and names no struct and no read. Only the reads that such a struct reaches are reported, so another reader that the same function calls reports nothing.

An argument that a field read gives, as in `(->box (:name y))`, takes the type that each struct's read gives.

A literal that meets the read takes the number type of each struct. With `cat` holding `:age int` and `drone` holding `:age u8`, `(defn next-age (x) (+ (:age x) 1))` returns an `int` for a `cat` and a `u8` for a `drone`.

A literal that one of the number types cannot hold, as `300` for a `u8`, is `L0406` at the literal.

The body of each copy gives the types of its result and of its other parameters. `(defn title-of (x) (clone (:title x)))` returns a `string` for a `film` whose `:title` is a `string`, and an `int` for a `book` whose `:title` is an `int`.

A call converts its arguments and its result as a call of a function that one struct reaches does, so a `string` read passes to a `(ref str)` parameter.

A use that the read cannot serve is `L0401` at the call.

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
