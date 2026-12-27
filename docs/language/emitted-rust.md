# Emitted rust

## Panic locations

**A panic names the innermost form that failed, in the user's source, by its file, line and column** ([RFC 0090](../../rfcs/0090-panic-locations.md)). A panic in a global's own expression follows the same rule, so `(def ratio (/ 10 (zero)))` names `(/ 10 (zero))`:

```text
thread 'main' panicked at src/main.knv:3:12:
attempt to divide by zero
```

- The file name and the column print as a diagnostic prints them.
- The report prints no hint about `RUST_BACKTRACE`. When that variable is set to anything but `0`, `stack backtrace:` and Rust's own backtrace follow the message.
- `main` starts with a call that installs the panic hook, the last module of `mod rt`. The hook reads a table of spans, the last line of the emitted `main.rs`. A library crate has no `main`, so it carries neither.
- A chain of `+`, `-`, `*`, `/` or `rem` that nests on the left, such as `(+ (+ big big) 1)`, emits as `big + big + 1`. Rust gives both additions one location, so a panic in the inner form names the outer form.
- An index into an element of a slice, such as `(at (at rows 0) 9)` over a slice of slices, emits as `rows[0][9]`. Rust gives both reads one location, so a panic in the outer form names the inner form.
- The hook knows a failed operation or index by Rust's own message. If a `rust` template panics with that exact message, such as `attempt to divide by zero`, or with one that starts with `index out of bounds: the len is `, the panic can name the form around the template. Any other message names the template's call.
- A panic inside a prelude function names the user's call that reached it. A known limit is `sum`: an overflow in `(sum (vec 9223372036854775807 1))` names a line of `prelude/iterator.knv`, because `sum` emits as a `fold` whose closure adds the numbers.
- A panic whose Rust location is outside `main.rs`, such as one inside a crate, keeps that Rust location.

## Formatting

The emitted Rust is formatted by `rustfmt` when `knave emit`, `knave build` or `knave run` writes it, a library crate's included, not by a compiler stage.

`rustfmt` reads the nearest `rustfmt.toml`, so the program's directory chooses the layout.

The panic hook and its span table join the program after `rustfmt`: the table's positions are those of the final text, and the hook is the same in every program, so it is already laid out.

On Unix, `rustfmt` runs with its soft stack limit raised to the hard limit, because it recurses once per statement of a block.

If `rustfmt` is missing or fails, or runs past `EmittedFormatting::TIME_LIMIT` and the command stops it, the command prints one note and writes the unformatted Rust.

## Names in Rust

| knave | Rust |
|---|---|
| `make-point` | `make_point` |
| type `point` | `Point` |
| `admin?` | `is_admin` |
| `add-item!` | `add_item` |
| `point->string` | `point_to_string` |
| constant `admin?` | `IS_ADMIN` |
| other punctuation | spelled out, so `+` becomes `plus` and `\` becomes `backslash` |
| a name made only of `-` and `_` | each character spelled out, so `-` becomes `minus` and `_` becomes `underscore` |
| a local named `_` | `_`, Rust's wildcard, which takes no number, so a read of it is an error, `L0245` |
| a character that Rust does not allow in an identifier | its code point, so `☃` becomes `u2603` |
| a Rust keyword | a raw identifier, so `type` becomes `r#type` |
| a program type or trait that hides a Rust prelude name | suffixed with `2`, so `sized` becomes `Sized2` |
| a local whose name a binding still in scope uses | numbered, so `n` becomes `n_2` |
| an item a macro introduced whose name a written item takes | the next free number, so the positional function of `car` becomes `make_car_2` beside a program's own `make-car`, and a struct or enum takes the number with no underscore, as `Point2` |

Every symbol the reader accepts that names an item becomes a valid Rust identifier. Two items the program wrote that become one Rust name in one module are an error at the second item, so `a-b` beside `a_b` is reported, never left to rustc.

A program type or trait that mangles to a name Rust's 2024 prelude brings into

scope takes the suffix `2`, so the emitted name never hides `Sized`, `Clone`,

`Iterator`, `Vec` or another prelude name. A `deftype` or `deftrait` path is

never renamed.

An item a macro introduced yields its Rust name to an item the program wrote, whatever the order of their uses.

The introduced item takes the next number that no other item of its module takes.

`knave check` and `knave types` print an introduced function under the name of the macro whose value position expands to it, so the positional function of `car` prints as `->car`.

They leave out an introduced function that no such macro names.
