# Printing

## Printing for a user

`print`, `println`, `eprint` and `eprintln` take any number of parts.

Each string literal part folds into one format string, and each other part becomes a `{}` placeholder, or a `{:?}` placeholder when its type's `deftype` writes `(format debug)`, as `duration`'s does.

So `(println "took " pause " at step " step)` emits `println!("took {:?} at step {}", pause, step)`.

Each other part takes the prelude trait `printable`, which includes every `display` type and adds `duration`.

`eprint` and `eprintln` write to standard error.

`str` folds its literal parts the same way, and with one part that is not a string literal it emits `x.to_string()`, so `(str year)` emits `year.to_string()`, and `(str pause)` emits `format!("{:?}", pause)`.

`str` as a value is that one-part function, so `(map (iter years) str)` turns each year into a `string`.

A `print` or `eprint` whose last part ends in a newline emits `println!` or `eprintln!` without that newline.

`prn` and `pr-str` print a value as a form the reader reads, through the `show` trait, described under [Printed forms](#printed-forms).

`(display type (value) parts...)` implements `display` for a struct or enum the program defines, and makes the type printable with `print`, `println` and `str`.

`subs` takes a `str`, a start and an end, and returns the `str` between them, so `(subs line 2 5)` emits `&line[2..5]`.

`pi` is Rust's `std::f64::consts::PI`, a `float`.

`remove-at!` removes the element at an index and returns it, so `(remove-at! items 0)` emits `items.remove(0)`.

## Printed forms

`unwrap-ok`, `unwrap-err` and `expect-ok` panic with the printed form of the other side, as in `called unwrap-ok on (err (->failure :line 3))`, so they need `show` of it. `option`'s `unwrap` and `expect` need no bound.

`prn` prints the printed forms of one or more values, separated by a space, and a newline, so `(prn 1 "a")` prints `1 "a"`.

`(prn)` is `L0352`.

`prn` as a value is a one-value function, and `eval` and the prompt print a result as `prn` prints it.

`pr-str` returns a printed form as a `string`, and a `(pr-str x)` part of `print`, `println`, `eprint`, `eprintln`, `str` or `display` prints it in place, while `prn` prints it on its own line.

Both need the `show` trait, backed by `Show` in the runtime.

A printed form uses only atoms and lists, and where the source can build the value, it is the source that builds an equal value, so a printed result pastes back into a program:

| Value | Prints as |
|---|---|
| an integer, such as `(the u8 7)` | `7`, with no type suffix: the type comes from the place, as a literal's does |
| a float, such as `(the f32 0.1)` or `1e100` | `0.1`, `1e100`: Rust's shortest round-trip text, which always holds a `.` or an `e` |
| infinity, negative infinity, NaN | `(/ 1.0 0.0)`, `(/ -1.0 0.0)`, `(/ 0.0 0.0)` |
| `true` | `true` |
| `(char "a")` | `(char "a")` |
| a `(ref str)` or a `string` | `"hello \"ana\"\n"`, with only the escapes the reader knows |
| `unit` | `(do)` |
| `(some 3)`, `none` | `(some 3)`, `none` |
| `(ok 1)`, `(err (str "bad"))` | `(ok 1)`, `(err "bad")` |
| `(pair 1 "a")` | `(pair 1 "a")` |
| a vector or a slice | `(vec 1 2 3)`, or `(vec)` when empty |
| `(ref x)` | what `x` prints |
| `(box 5)` | `(box 5)` |
| a `sorted-map` | `(sorted-map "a" 1 "b" 2)`, in key order |
| a `hash-map` | `(hash-map "amy" 2 "zed" 1)`, sorted by each key's printed text, so one program prints the same text on every run |
| `(->point 4 3)` | `(->point :x 4 :y 3)` |
| `(shape/circle 1.0)`, `shape/empty` | `(shape/circle 1.0)`, `shape/empty` |
| a case with a struct payload | `(shape/labeled "box" 2.0)`, its fields by position |
| `io-error`, a `parse-error` | `(io-error "No such file or directory (os error 2)")`: the type applied to its `display` text, which reads but does not evaluate |

Nested values nest their forms, and a printed form never holds a newline.

A struct and an enum print through `show`'s `structural` clause in `prelude/text.knv`, so a struct prints as the `->` call that `defstruct` defines, and a kernel `struct` prints a form that does not evaluate.

The `Box` that a recursive enum requires prints as nothing, because the source never writes it.

A closure, an iterator and a function have no source that rebuilds them, so they do not implement `show`, and neither does a struct or enum whose field or payload holds a function type, so no printed text holds an address that changes between runs.

A program writes its own form with `(show type (value) form)`, a prelude macro over `impl`, as `display` is. The form is a list whose head is a symbol, and each argument prints with `show`, so `(show money (m) (dollars (/ (:cents m) 100)))` prints `(dollars 12)` for 1200 cents. A bare symbol prints its name, so `(show origin (o) origin)` prints `origin`. Any other form is `L0301`.

## The `display` trait

The prelude's `display` trait declares `fmt`, and the prelude's `display` macro writes the implementation from printing parts:

```lisp
(struct point (x int) (y int))
(display point (p) "(" (field p x) ", " (field p y) ")")
```

The parts follow `println`: a string is literal text, any other form prints with `display`, and `(str ...)` splices.

A `(pr-str ...)` part prints its value's printed form.

When the parts are exactly one `match` form, each form of an arm's body is a part, so `((circle r) "circle " r)` writes both forms and an arm does not follow the `do` rule.

A `(do ...)` is one part, for an arm that needs statements.

The rule applies again to an arm whose only part is a nested `match` or `if`.

A single `if` form writes each branch as its parts the same way.

The type then works with `print`, `println`, `str`, and as the error type of a `main` that returns a `result`.

An implementor that is not a struct or enum of the program is an error, `L0445`.
