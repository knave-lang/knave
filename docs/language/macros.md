# Macros

## What a macro is

A macro is a function from form to form that runs at compile time:

```lisp
(def defn
  (macro (form)
    (list (quote def) (nth form 1)
          (prepend (quote fn) (drop form 2)))))
```

Macro bodies run in the compiler's interpreter. They use the kernel forms, the built-in `code` module, and functions that use only those. A `rust` definition belongs to the program, so macro code cannot run `+`, `<` or any other Rust template. To compute in the program, a macro returns the code, as in `(template (+ (unquote x) 1))`.

The compiler checks every macro body and the functions it reaches, even a macro nothing calls. A mistake is reported where the macro is defined, even in a branch that never runs.

A macro also answers for its name in value position.

When a program uses a macro's name as a value, as in `(let (build ->car) ...)`, the expander calls the macro with the bare symbol as its form.

If the macro returns a form, the expander uses that form in place of the name.

If the macro fails, the program gets the error `is a macro, not a value`, unless it passes a limit of macro expansion, which reports its own error.

A macro that handles value position tests its form with `symbol?`.

A macro that takes its form apart with `first`, `rest` or `nth` fails on a symbol, so it keeps the error.

The prelude cannot provide this, because a macro runs only at the head of a list, and only the expander sees a macro's name standing alone.

`defrule-with-value` from `prelude/macros` is `defrule` with a value: `(defrule-with-value + add rule...)` takes the rules for a call, and a bare `+` expands to `add`.

So `+ - * / < <= > >= = not=` work as values, each a function of two arguments, and `(reduce (iter v) 0 +)` emits what `(fn (total item) (+ total item))` does.

`-` as a value subtracts, and `neg`, a function, is unary minus.

`some`, `ok` and `err` answer the same way, each a function of one argument, so `(map (iter v) some)` emits `v.iter().map(|value: &i64| Some(value))`.

`inc`, `dec`, `zero?`, `pos?`, `neg?`, `even?` and `odd?` from `prelude/number` answer the same way, each a function of one number, so `(map (iter v) inc)` emits `v.iter().map(|x: &i64| *x + 1)`.

Each call emits the operator it names, as `(inc x)` emits `x + 1` and `(odd? x)` emits `x % 2 != 0`.

`even?` and `odd?` take only an `integer` type, and emit `u8::is_multiple_of(x, 2)` on a `u8` and `crate::rt::is_even(x)`, a runtime function, in a function generic over `integer`.

The compiler's macro-as-value rule needs no exception, because each operator is an ordinary macro.

`and`, `or` and `println` have no value form, `L0304`.

**A definer that fails reports one error.**

`defn`, `defmacro`, `defstruct`, `defenum`, `deftrait` and `deftype` declare the names they define, with `declare-definition`, `declare-macro-definition` and `declare-type-definition` from the `code` module, before their own checks.

`defrule` declares nothing, because it checks nothing that can fail: an error in a rule's template, such as a pattern variable at the wrong depth, shows once, at the first call in source order that selects the rule.

When the definer's top-level call fails, the expander binds each declared name, so `(area 1)` after a failed `(defn area "doc" (w) w)` adds no `L0201`, and a use of the type or the constructor after a failed `defstruct point` adds none either.

A failed `defenum` declares each case under its qualified and its short name, and a failed `deftrait` declares each method, so `(area s)` or a pattern `(circle r)` adds no `L0201` or `L0231`.

A definer that fails inside a body binds each value name it declares as its own local for the rest of the body, so `(defn outer () (defn inner "doc" (x) x) (inner 1))` reports the `L0328` alone, and a call of a failed macro there skips its arguments too.

A `def` that `L0208` rejects inside an expression, such as an `if` branch, binds its name the same way for the rest of the innermost body around the expression, so `(defn main () (if true (defn g () 1) 0) (println (g)))` reports the `L0208` alone.

A later definition of a failed name replaces it with no `L0203`, so a fixed copy below a broken one reports only the broken one.

Macro code that calls a failed name reports `L0308`, as it does for any definition with errors.

A user definer declares its names the same way, so its failures report once.

A call of a failed function still checks its arguments, so `(area (missing-width) 2)` reports the `L0201` for `missing-width`, while a call of a failed macro skips its arguments, which need not be code the program could run.

A module-level call of a failed macro can only define, so it binds each symbol argument that resolves to nothing as a failed value: `(my-def foo)` after a failed `my-def` leaves `foo` quiet, and a typo such as `fooo` still reports `L0201`.

A misspelled name, such as `aera`, still reports `L0201`, with the failed name as its suggestion.

A name that no declaration reaches stays unbound: `(defn area)` does not match the shape of `defn`, so the call fails before `defn` declares `area`, and `(area 1)` reports `L0201`.

A `use` that fails binds each name it lists the same way, as a failed macro and a failed type, because the compiler cannot know what the name was.

A `use` whose module does not resolve or load, as with `L0204`, `L0252` or `L0255`, binds every listed name, and an `L0205` binds the one name the module does not export, so a later use of such a name adds no `L0201` and a call of it skips its arguments.

A later `use` or definition of the name replaces it with no `L0203`.

The prelude also provides each of these:

- `defn` for a function definition
- `the` for a typed value, which binds the value under its written type, so `(let (readings (the (vec string) (vec))) ...)` emits `let readings: Vec<String> = Vec::new();`
- `->` and `->>` for threading a value through calls
- `let-match` for binding the parts of a value with patterns
- `let-try` and `try->` for propagating errors
- `assoc` and `assoc-in` for changing a value

A macro template that binds names for its own forms uses `let`, because a template is one expression, as `let-try`, `the` and the comparison chains in `prelude/number.knv` do.

Only the prelude `let` expands to `local`, and `defmacro` builds `local` for the steps of a macro's body, which are the steps of a function body.

`prelude/macros`, the `defrule` machinery under `prelude/internal/` and the functions of `prelude/syntax` that `let` is built from keep `(do (local ...) ...)`, because `let` cannot run while its own expansion is being built.

`defn` with a plain parameter list expands to `def` and `fn`.

`->` passes the value as the first argument of each call, and `->>` as the last.

## `defmacro`, `template` and `defrule`

The prelude builds three tools on top of `macro`:

| Tool | Example |
|---|---|
| `defmacro` | `(defmacro unless (test body ...) (template (if (unquote test) (do) (do (splice body)))))` |
| `template` | `(template (def (unquote name) (splice body)))` |
| `defrule` | `(defrule unless ((test body ...) (if test (do) (do body ...))))` |

A `defrule` clause is a pattern and a template.

In a pattern, `name ...` matches zero or more forms, at any depth, and `(quote name)` matches the symbol `name` itself.

The repeated variables that a template fills together under one `...` must have the same length: with `(defrule zip (((a ...) (b ...)) (vec (pair a b) ...)))`, the call `(zip (1 2) (4 5 6))` is `L0330`, with a caret on the `6` that has no matching `a`.

A `defmacro` parameter list is a pattern in the same language.

Write a macro with `defrule` when its expansion follows from the shape of its call. Use `defmacro` only for a macro that computes, such as one that counts forms or builds names. `dotimes` and `case` need no computation. The prelude has neither, so a program that wants them writes them, as here:

```lisp
(defrule dotimes
  (((index count) body ...) (for-each (range 0 count) (fn (index) body ...))))

(defrule case
  ((value clause ...) (let (subject value) (case-clauses subject clause ...))))

(defrule case-clauses
  ((subject ((quote else) body)) body)
  ((subject (test body) clause ...)
   (if (= subject test) body (case-clauses subject clause ...))))
```

One implementation per name keeps the compiler small. Compile-time twins of the prelude's Rust templates would disagree with Rust on integer width, overflow, division by zero and floats. Most macros need no computation when written with `defrule`.

## Hygiene

Macros are hygienic. The expander uses sets of scopes:

- Every symbol carries a set of scopes.
- A module, a `fn` and the rest of a body after a `local` each add a fresh scope to the forms inside them.
- Each macro call adds a fresh introduction scope to its input and flips it on its output, so only the symbols the macro introduced carry it.
- A macro call in a definition context also adds a use-site scope to its input. Binders that a definition introduces lose their use-site scopes.
- A reference resolves to the binding with the same name and namespace whose scope set is the largest subset of the reference's scopes.
- `quote` removes the scopes of enclosing `fn`, `local` and `where` forms and of definition-context macro calls from its datum. Quoted names in different helper functions can then refer to each other, and a macro's local variables never leak into the code it returns.

Hygiene gives three guarantees:

1. A binding that a macro introduces never captures a user's binding, and a user's binding never captures the macro's.
2. A free symbol in a macro's output means what it meant where the macro was defined.
3. A name that comes from the macro's input binds in the user's scope.

A `rust` template's own binders are hygienic too. A name written as `{!name}` takes a fresh Rust name at each use, so a template's closure parameter never hides a name that the program's code captures. The template keeps the name when no name at the call uses it, so `numbers.sort_by(|left, right| ...)` reads as hand-written Rust.

`(symbol context part...)` builds a symbol with the scopes of `context`. It is the one deliberate way to introduce a name the user can see:

```lisp
(defstruct point :x float :y float)   ; defines ->point
```

Field names are not hygienic. They are looked up through the struct type.
