---
name: writing-knave
description: Rules for writing, designing, fixing and reviewing Knave code, a Lisp that compiles to Rust. Use this skill before you write, edit, run, test or explain a `.knv` file, and to read an error that the `knave` command reports.
metadata:
  knave-version: "{knave-version}"
---

# Writing Knave

**NEVER write a form from memory of another language.** Take each form from this file or from `knave doc`.

**Before you write Knave code, run `knave --version`.** If it prints a version other than `{knave-version}`, trust `knave doc` over this file.

## Design principles

### Data-driven application design

**Give each domain concept a struct or an enum.** Make illegal states unrepresentable.

- Give each state its own enum case, such as `(defenum button-state on off)`.
- Choose behavior with an enum value. NEVER choose behavior with a `bool` parameter or field.
- Wrap a unit or an identifier in a one-field struct, such as `(defstruct money :cents int)`.
- Give each concept its own struct, even when another struct has the same fields, such as `(defstruct position :x int :y int)` and `(defstruct offset :x int :y int)`.
- Use a `defenum` in place of a `bool` flag plus an `option` field, such as `(defstruct tracking-number :code string)` and `(defenum shipment pending (shipped tracking-number))`.

### Functional core, imperative shell

**Each module is one of four kinds:**

- **Domain module:** holds one domain concept, represented as structs and enums, and the functions on them. Examples: `order.knv`, `payment.knv` or `line-item.knv`.
- **Workflow module:** holds one step of a process. Examples: `place-order.knv` or `refund-order.knv`.
- **Edge module:** wraps one outside system, such as a command-line tool, the file system or the clock. Example: `payment-gateway.knv`.
- **Shell:** `main` and the functions it calls, which wire the other kinds together.

**Domain and workflow modules form the functional core: each of their functions is pure.** Edge modules and the shell form the imperative shell.

- If a type holds an invariant, export a function that parses into it and returns a `result`. NEVER export the type's constructor. Otherwise, export the type and its constructor, as `(export money ->money)`.
- A domain or workflow module NEVER imports an edge module. An edge module imports only domain modules. Only the shell imports all three kinds.
- If a workflow needs an outside system, return the action as a value, or take the edge function as a parameter.
- Keep the application state in one value. Compute the next state with a pure function of the old state and the input.
- An edge module returns domain types. It parses each output with a pure function from a domain module, such as `json->order`, and maps each failure to one error enum.
- A decision is a choice of what the program does next. NEVER put a decision in an edge module.
- Read input and write output only in an edge module or the shell.

### Data over functions, functions over macros

**PREFER data OVER functions, and functions OVER macros.** A function wins only where no value can express the logic. A macro wins only for a form that binds a name or leaves an argument unevaluated.

- Represent a request, an event or a rule as a struct or an enum value.
- Keep a table of fixed facts in a `def`, such as a `vec` of structs.
- If the caller defines the computation, as with `map`, take a `fn` parameter. Otherwise, take a value.
- PREFER an enum with a `match` OVER a `deftrait`. A `deftrait` wins only when code outside the application adds a type, or when the trait names a Rust trait.
- If each branch of a `match` would do the same work with a different value, return only the value from the `match`. Do the work once, outside it.

### Configuration and dependencies as data

**Pass each setting and each dependency, such as an input source, as a parameter in a struct or an enum.**

- Gather the settings in one struct, such as `(defstruct settings :host string :port int)`. Build that struct in `main`.
- A `def` holds only a constant, a value that is the same in every run.

## Code rules

- NEVER write a `match` or an `if` inside another one. Write the inner form as a named function.
- Thread a value through two or more calls with `->`, which passes the value as the first argument. Every sequence function, such as `map` and `filter`, takes the sequence first.
- If each call takes the value as its last argument, thread with `->>` instead.
- End the name of a predicate with `?`, such as `admin?`, `empty?` or `paid?`.
- End the name of a function that mutates its argument with `!`, such as `push!`, `sort!` or `reverse!`.
- Name a conversion `a->b`, such as `text->number` or `order->json`. A conversion returns the same information in another type.
- To go through every case of an enum, write `(cases name)`. NEVER write out every case by hand; a hand-written list is for a chosen subset or order.
- Return a `result` for a failure the caller can expect, such as bad input. Give each such failure its own case of one error enum.
- `try` converts a failure of another type to the enum case that holds that type. If `try` converts a failure in a function, give that function a `type` signature that names the error enum.
- A `loop` body is a function of its own, so `try` converts no failure inside it. Inside a `loop`, call a function whose `type` signature names the error enum.
- Give the error enum an `error->message` function that returns a sentence for the user.
- Put the work that can fail in a function that returns a `result`. In `main`, call that function and `match` on the result. Print `(error->message failure)` with `eprintln`. Then call `(exit 1)`.
- Return an `option` for a value that can be absent.
- NEVER call `unwrap`, `expect`, `unwrap-ok`, `unwrap-err` or `expect-ok` outside a `deftest`.
- NEVER write a type that `knave check` or a rule in this file does not ask for. The compiler infers each type and how each parameter is passed, and a written type without `ref` takes ownership of the argument.
- If `knave check` reports a use of a moved value, remove the written type that took ownership. If no written type did, read the value before the move. If two places each own the value, write `(clone value)`. NEVER write a `clone` only to silence a moved-value error.

## Idioms

| To | Write |
| --- | --- |
| define a struct | `(defstruct name :field type ...)` |
| define an enum | `(defenum name case (case type) ...)` |
| build a struct | `(->name :field value ...)` |
| read a field | `(:field value)` |
| write an enum case | `enum/case` or `(enum/case value)` |
| list every enum case | `(cases enum)` |
| choose by enum case | `(match value (case body ...) ((case name) body ...))` |
| bind names | `(let (a 1 b 2) body ...)` |
| branch on tests | `(cond (test body ...) (else body ...))` |
| return a failure to the caller | `(try value)` |
| bind values that can fail | `(let-try (a value b value) body ...)` |
| state the type of a function | `(type name (fn (type ...) type))` |
| read the arguments | `(command-line-args)` |
| read a line of input | `(read-line)` |
| read all of standard input | `(slurp stdin)` |
| write a file | `(spit path text)` |
| print text or a value | `(println text)` or `(prn value)` |

## Examples

A `=>` line shows the value of the form above it, as `knave eval` prints it.

```knave
(defstruct order
  :payment payment
  :line-items (vec line-item))

(defenum payment
  pending
  (paid money))

(defstruct line-item
  :price money
  :quantity int)

(defstruct money
  :cents int)

(defn order-total (order)
  (->money :cents (-> (:line-items order)
                      (map line-item-total)
                      (map :cents)
                      sum)))

(defn line-item-total (line-item)
  (let (price (:cents (:price line-item))
        quantity (:quantity line-item))
    (->money :cents (* price quantity))))

(defn paid? (order)
  (match (:payment order)
    (pending false)
    (paid true)))
```

```knave
(defenum line-item-error
  (invalid-number (parse-error int))
  (invalid-quantity int))

(defstruct line-item
  :price money
  :quantity int)

(defstruct money
  :cents int)

(defn main ()
  (match (parse-line-item "450" "2")
    ((ok line-item) (prn line-item))
    ((err failure) (eprintln (error->message failure)) (exit 1))))

(defn parse-line-item (price-text quantity-text)
  (let-try (cents (text->number price-text)
            quantity (text->number quantity-text))
    (if (>= quantity 0)
      (ok (->line-item :price (->money :cents cents)
                       :quantity quantity))
      (err (line-item-error/invalid-quantity quantity)))))

(type text->number
  (fn ((ref str))
    (result int line-item-error)))

(defn text->number (text)
  (ok (try (parse text))))

(defn error->message (failure)
  (match failure
    ((invalid-number cause) (str "not a number: " cause))
    ((invalid-quantity quantity)
     (str "a quantity must be 0 or more, got " quantity))))

(parse-line-item "450" "-1")
=> (err (line-item-error/invalid-quantity -1))

(parse-line-item "450" "two")
=> (err (line-item-error/invalid-number (parse-int-error "invalid digit found in string")))

(error->message (line-item-error/invalid-quantity -1))
=> "a quantity must be 0 or more, got -1"
```

## Project structure

```text
shop/
├── project.knv                    (defproject shop :knave "{knave-version}")
├── src/
│   ├── main.knv                   the entry, which defines main (lib.knv in a library)
│   └── checkout/
│       ├── order.knv              a module, imported as (use checkout/order order-total)
│       └── payment.knv            a module that order uses
├── tests/
│   ├── unit/
│   │   └── checkout/
│   │       ├── order-tests.knv    the unit tests of checkout/order
│   │       └── payment-tests.knv  the unit tests of checkout/payment
│   └── integration/
│       └── checkout-tests.knv     integration tests: several modules called together
└── tasks/
    └── deploy.knv                 the task that knave task deploy runs
```

## Tests

- Write a unit test for each exported function of a domain or workflow module, in the mirrored file under `tests/unit/`.
- Test a private function through the exported functions that use it.
- Write one test for each error case. Compare the error's message, because an error that holds an outside failure, such as an `io-error`, cannot be compared with `=`.

```knave
(use checkout/line-item ->line-item ->money error->message parse-line-item)

(deftest parse-line-item-reads-the-price-and-quantity
  (assert (= (unwrap-ok (parse-line-item "450" "2"))
             (->line-item :price (->money :cents 450) :quantity 2))))

(deftest parse-line-item-rejects-a-negative-quantity
  (assert (= (error->message (unwrap-err (parse-line-item "450" "-1")))
             "a quantity must be 0 or more, got -1")))
```

## Commands

| Command | What it does |
| --- | --- |
| `knave doc "(module prelude)"` | Lists every prelude form. A module lists fewer, such as `"(module prelude/io)"`. |
| `knave doc <name>` | Explains a form, or an error code such as `L0501`. |
| `knave check` | Checks the program from the project's `:entry` and prints its errors and warnings. |
| `knave eval <file> '<form>'` | Prints the value of a form, with the file's definitions in scope. |
| `knave run -- <arguments>` | Runs the application with its arguments. |
| `knave test` | Runs the tests under `tests/`. |
| `knave task` | Lists the tasks of the project and of its libraries. |
| `knave task <name> <arguments>` | Runs a task, such as `knave task deploy --env staging`. |
| `knave fmt` | Lays out the files, by the shapes of the project and its libraries. Fetches a git library that `knave check` would fetch. |
| `knave lint` | Prints style warnings. |

**The task is done when `knave check`, `knave test` and `knave lint` print no error or warning, and `knave fmt --check` lists no file.**

## Rust habits that fail

| Rust | Knave |
| --- | --- |
| `i64`, `f64`, `String`, `&str` | `int`, `float`, `string`, `(ref str)` |
| `Vec<T>`, `Option<T>`, `Result<T, E>` | `(vec t)`, `(option t)`, `(result t e)` |
| `x += 1` | `(set! x (inc x))` |
| `x as u8`, `u8::try_from(x)` | `(the u8 (convert x))` |
| `x == y`, `x != y` | `(= x y)`, `(not= x y)` |
| `v.len()` | `(len v)` |
| `p.0`, `p.1` | `(first p)`, `(second p)` |
| `Some(v) => v`, `None => 0` | `((some v) v)`, `(none 0)` |
| `Ok(())` | `(ok (do))` |
| `r.map_err(Error::Case)` | `(map-err r (fn (cause) (error/case cause)))` |
| `format!("x = {}", x)` | `(str "x = " x)` |
| `"ana"` where a `String` is needed, such as a field or a returned value | `(str "ana")` |
| `return x` | `x` as the last form |
| `[1, 2]`, `vec![1, 2]` | `(vec 1 2)` |
| `use m::f;`, `pub fn f` | `(use m f)`, `(export f)` |
