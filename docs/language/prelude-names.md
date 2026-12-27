# Prelude names

## The six rules

Every prelude name follows six rules, the first five from [RFC 0046](../../rfcs/0046-names.md) and the last from [RFC 0059](../../rfcs/0059-consistent-syntax.md#decision):

1. A name is kebab-case.
2. A predicate ends with `?`.
3. A function that changes an argument ends with `!`. A `!` name next to a plain name is the plain name's in-place form, as `reverse!` is to `reverse`.
4. A prelude type constructs by its own name, as `vec` and `pair` do. A `defstruct` type constructs by `->name`, as `->car` does.
5. One concept has one name.
6. A form that defines a name starts with `def`, as `defn`, `defstruct`, `defenum` and `deftrait` do. A form that only extends one, such as `impl`, `derive`, `type`, `use` and `export`, does not.

These names break a rule:

- `(str ...)` builds a `string`, an exception to rule 4.
- `inc` and `dec` abbreviate *increment* and *decrement*, as `str` abbreviates *string*, an exception to spelling a name out. Each is a short name that programs write often, and `inc` and `dec` are Clojure's names.
- `struct`, `enum`, `trait`, `rust-type` and `rust-trait` define a name without `def`, an exception to rule 6. They are kernel forms that the prelude does not re-export, and its `defstruct`, `defenum`, `deftrait` and `deftype` expand to them.
- A crate's name in `project.knv` stays as crates.io writes it, as `tokio_util` or `Inflector`, an exception to rule 1. The name is Cargo's: it binds nothing in a program.
- `int` and `i64` name one type, and so do `float` and `f64`, an exception to rule 5. `int` and `float` are the names that print, and `i64` and `f64` are the spellings where the width is the point.
- `then-some` and `then-ok` break rule 5 until one `then` replaces them, which needs type-checker work that [issue #280](https://github.com/knave-lang/knave/issues/280) tracks.
