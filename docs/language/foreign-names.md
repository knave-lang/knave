# Foreign names

## The form

`(foreign-names term "purpose" :language (name ...) ...)` states what other languages call a definition:

```lisp
(foreign-names vec "build a vector"
  :clojure (vector)
  :common-lisp (vector)
  :scheme (vector)
  :racket (vector))
```

A program imports the form with `(use prelude/foreign foreign-names)`.

The form emits no Rust. It adds a note for each name to its module's notes under `foreign-names`.

Write the form beside the definition it names.

The term is a definition of the module that holds the form. `prelude/prelude.knv` also names the kernel's forms and constants.

A bare term names the value binding, or the type binding when the name has no value binding. `(type name)` names the type binding.

The purpose completes "to ..., knave uses `term`". A form without a purpose gives the help ``knave calls Rust's `into-iter` `iter` ``.

`:help "text"` in place of the purpose states a fix that is more than another name. The help then shows the text and no replacement. A form holds a purpose or a `:help`, not both.

`:given type` before the languages, where `type` names a type, states that the names are for a call that got a value of that type. An unknown name never gets the help of such a form.

The languages are `:rust`, `:python`, `:javascript`, `:clojure`, `:common-lisp`, `:scheme` and `:racket`. `languages` in `prelude/foreign.knv` declares them and the names that a help shows.

A form that breaks one of these rules is `L0301` at the part at fault.

## The names

Write a name as the language's standard library or reference writes it, with `-` for `_` and `/` for `::`, so `String::from` is `String/from`. A name that holds `_` or `::` is `L0301`.

NEVER state a name that only an earlier knave release used.

NEVER state a name that equals a prelude definition with the same meaning, such as Python's `len`.

A pull request that adds a name links the page of the language's library or reference that holds the name.

One module states a name once for each language. Forms of several languages that share a name for one term agree on the purpose, the `:help` and the `:given`. For this rule, `name` and `(type name)` are one term. Any other repeat is `L0301` at the later name.

## An unknown name

An unknown name matches a stated name when the two are equal after `_` reads as `-` and `::` reads as `/`.

An unknown name also matches a `:rust` name that holds a letter when both give one Rust identifier by [Names in Rust](emitted-rust.md#names-in-rust), so `push_str!` matches `push-str`. An operator such as `%` matches only as written. If one stated name equals the unknown name and another only gives the same Rust identifier, the equal one decides.

A stated name counts only when the term's own name, written where the unknown name is, refers to the term. A help never names a definition that the program cannot use there.

In a macro body, a term counts only if macro code can run it where the unknown name is.

The compiler puts the term in place of the unknown name, in the call that the program wrote. It lowers that form as a body item if the program wrote the call directly in a body, and as an argument otherwise.

The term counts if the form lowers and passes the check that reports `L0306`, `L0316` and `L0317`. So `(vector x x)` gets no help there, and `(lambda (y) y)` still gets `fn`.

So a macro that expands to `local` gives a help directly in a body, and none in an argument, an `if` branch or a `let` value. A macro that expands to a `recur` of the code around it gives no help outside a body, not even in a branch where that `recur` could run.

An argument with an error of its own, such as a second unknown name, does not decide: a local name stands in for it.

This rule also drops a `:help` whose term does not fit the call as written. So `(return x)` gets no help in a macro body, because `(fn x)` does not lower.

A name inside a `template` is code of the program, so `vector` there gets `vec`. A type name in a macro body needs only the rule of the term's own name.

If every term that the name fits is dropped this way, the error shows no help and no similar name.

One help names every language that shares the name and the term, in the order that the forms state them.

The help writes the foreign name as the form states it, so `push_str!` gets "which Rust calls `push-str`". The error's title keeps the name that the program wrote.

If the stated name is also the term's own name, a `:help` says that the two differ, so `read_line` gets "knave's `read-line` differs from Rust's".

When the name fits several terms, the help lists each term with its languages, in name order, and shows no replacement.

The compiler reads the notes and states no foreign name of its own.
