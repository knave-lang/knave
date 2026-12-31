# RFC 0109: `knave eval` sets aside the definitions that do not check

**Status:** Accepted
**Date:** 2026-12-14

## Problem

`knave eval` runs nothing when the module has an error, even an error in a definition that the forms never reach ([RFC 0049](0049-eval-amendments.md), decision 2). A user in an editor who is halfway through an edit of `f` cannot evaluate `g`, though `g` has nothing to do with `f`:

```lisp
(defn f (x) (+ x "one"))

(defn g (x) (* x 2))

(defn h (x) (f x))
```

```text
$ knave eval broken.knv '(g 1)'
error[L0404]: `(ref str)` does not implement `number`
 --> broken.knv:1:18
  |
1 | (defn f (x) (+ x "one"))
  |                  ^^^^^ this needs `number`
...
exit 1
```

RFC 0049 deferred the finer rule because it needs a step that finds what each form reaches. The rule must need no stateful session: each `eval` call sees the module's text and the forms, and nothing persists between two calls.

Two facts of the language shape the rule.

- **Inference flows from callers.** A definition's types can depend on the definitions that use it. With `(def big 200)` and `(defn f () (+ big (the u8 1)))`, `big` is a `u8`, so `knave eval pinned.knv '(+ big 100)'` panics with `attempt to add with overflow`. Without `f`, the same form prints `300`. A definition without an error of its own can therefore carry types that a broken definition decided, and the checker produces no typed program for a module with an error. Whatever runs must be checked again without the broken definitions.
- **Removing a definition can break another.** With `(def nothing none)` and `(defn f () (unwrap-or nothing 1))`, the module checks. Without `f`, `nothing` is `L0407`, because no use fixes its type. So one pass of removal is not always enough.

The prompt already answers the same question for its own buffer. When an input breaks a buffered definition, the prompt sets that definition aside with `L0249`, checks again, and repeats until the rest checks ([RFC 0051](0051-repl-redefinition.md)). A later input that names a set-aside definition gets `L0201` with a note that says why the name was set aside.

## Options

### Set aside each broken definition and everything that reaches it, then check the rest

`eval` treats the module's top-level forms as the prompt treats its buffered inputs, and the evaluated forms as the prompt treats the entered input:

1. `eval` checks the module without the forms, as `knave check` does.
2. Each error is located by the prompt's rule of [The prompt](../docs/language/prompt.md), with the forms as the new input. An error located at no input, or inside the forms where they are text of the module, is the forms' error: `eval` reports it and runs nothing, as it does today. Every other error is located at a top-level form of the module: the input of its outermost `in this macro call` label, then the input of its primary label, then the earliest `use` that reaches the file of its primary label.
3. `eval` sets aside each top-level form that holds an error, and in the same round each top-level form that names a set-aside definition, directly or through other top-level forms. An `impl` or a `derive` is named by every form that names its trait or its type.
4. `eval` checks the rest, again without the forms. If the rest has a new error, as `nothing` does above, `eval` repeats from step 2. Each round sets aside at least one form, so the rounds end.
5. If the forms name a set-aside definition, directly or through other definitions, `eval` reports the errors that set aside the definitions they reach, as `knave check` prints them, and runs nothing. Otherwise `eval` checks the rest together with the forms, and the forms run against it.

The rule depends only on the module's text and the forms, so it needs no session. A module that checks takes one round and behaves exactly as it does today.

Applied to the module of the problem:

| Forms | Round 1 sets aside | The forms reach | `eval` |
| --- | --- | --- | --- |
| `(g 1)` | `f` for its `L0404`, and `h`, which names `f` | `g` | runs and prints `2` |
| `(h 1)` | the same | `h`, then `f` | reports `f`'s `L0404`, as `check` prints it, runs nothing and exits 1 |
| `(f 1)` | the same | `f` | the same |

Before the build, evaluating the rest of the module by hand showed what each row prints:

```text
$ cat rest.knv
(defn g (x) (* x 2))
$ knave eval rest.knv '(g 1)'
2
```

The second and third rows report the error that `knave check broken.knv` prints above, with exit 1, the code that the table of [Eval](../docs/language/eval.md) gives when the module or the forms have errors.

### Set aside one round at a time, as the prompt does

Steps 1, 2 and 4 of the option above, without step 3: each round sets aside only the forms that hold an error, and a form that names a set-aside definition gets `L0201` in the next round and is set aside then. It reuses the prompt's loop unchanged.

Each round expands and checks the whole module again, so a chain of definitions takes one round per link. On a debug build, the prompt takes 1.18 s to accept a 50-link chain where each link adds 1 to the next, and 1.93 s when a later input breaks the last link and sets aside the other 49, one round each. `knave check` takes 0.24 s on the 400-link `tests/fixtures/corpus/call_chain.knv`, so breaking its last link would cost about 400 rounds, most of a minute.

A form that reaches the broken definition also gets `L0201`, `cannot find h`, with a note in the shape of the prompt's, `` `<input 5>` set aside `k`: cannot find `h` in this scope ``, rather than `f`'s own error.

### Find the reach from one check, and run without checking again

`eval` checks the module once, locates each error at a definition, and runs the forms if no definition they reach holds an error.

The checker produces no typed program when any error occurs, so there is nothing to emit. Even with one, inference from callers means a definition without an error can carry types that a broken definition decided, as `big` does above.

### Always check only what the forms reach

`eval` cuts the module down to the forms and the definitions they reach, every time, and checks that.

On a module that checks, a form could then print what `knave run` would not. In `pinned.knv` above, `(+ big 100)` prints `300` under the cut and panics with overflow in the whole program. The cut also drops the errors of the definitions the forms do not reach from every `eval`, whether or not the user is mid-edit.

### What `eval` reports about a set-aside definition that the forms do not reach

The forms run, so these reports cannot be errors without an exit code that contradicts them. Three choices:

- **A note per error that set a definition aside.** A note is a `Diagnostic` with a span and no code ([RFC 0049](0049-eval-amendments.md), decision 1). Its span is the error's primary span, so an editor still marks the place in `f`, and its message says that `eval` set the definition aside, such as `` `eval` set aside `f`, which does not check ``, with the error's title as a note line. A definition set aside only because it reaches another one gets no note, so a broken link at the end of a 400-link chain prints one note, not 400.
- **Nothing.** `eval` reports only what the program it runs holds. An editor client that replaces its diagnostics with each reply, as the Conjure client of `rm-293d` maps them to `vim.diagnostic`, would clear `f`'s error from the buffer on each evaluation of `g`.
- **The prompt's `L0249` warning.** Its message names the input that set the definition aside, `` set aside `h` after `<input 5>` ``, and its help says to enter the definition again. `eval` has no such input and no prompt to enter it at, so the warning would need a second wording under the same code.

## Recommendation

Set aside each broken definition and everything that reaches it, then check the rest, and report each error that set a definition aside as a note.

- It is the prompt's rule, applied to a module that `eval` reads in full on each call, so the two commands decide the same question the same way, and no session holds state between calls.
- Setting aside everything that reaches a broken definition in the same round keeps a module that has one error to two rounds, whatever the length of its chains. A third round happens only when the removal itself breaks a definition, as with `nothing`.
- A module that checks behaves as it does today, so the forms see the same types under `eval` as under `run`.
- A form that reaches the broken definition reports that definition's own error, the one the user must fix, not a missing name.
- A note keeps the exit code of a run that succeeded and still lets an editor mark the broken definition.

The build needs the expansion survey to record, beside each top-level form's bound names, the module-level names it names. It needs this even when another form fails to expand, because a form that fails to expand holds an error and is set aside anyway.

When a definition is set aside, the rest may infer other types than the whole module would once it is fixed: if `f` in `pinned.knv` were broken, `(+ big 100)` would print `300`, and after the fix it would panic. No checked whole program exists while `f` is broken, so no rule can give the forms the types of the fixed module.

## Decision

The project owner accepted the recommendation on 2026-12-20 (decision rm-8962, option `accept`): `eval` sets aside each broken definition and everything that reaches it, checks the rest, and reports each error that set a definition aside as a note. This replaces decision 2 of [RFC 0049](0049-eval-amendments.md).

The project owner settled four points from 2026-12-29 to 2026-12-31:

- **Each round checks the module without the forms** (decision rm-65e1, option `module-alone`). The accepted text checked the module together with the forms, so a form could decide whether the file is correct. With `(def nothing none)`, the form `(unwrap-or nothing 1)` would then run, though `knave check` reports `L0407` for the file. It now reports that `L0407` and runs nothing.
- **A lint has no role in `eval`, at any level** (decision rm-03ec, option `lint-only`). Only `knave lint` reports lints. `eval` prints no lint, sets no definition aside for one, and stops for none.
- **`eval` knows every name that a `use` brings in, or it runs nothing** (decision rm-f56c, option `stop-if-unknown`). A `use` hides its names if it is malformed, if its module is not found or cannot be read, if the module does not export a name of the `use`, or if the definition behind such a name does not expand. `eval` then reports the errors of that `use` and checks no evaluated form. A `use` in a library counts the same. With a misspelled `(use trr big)`, where `big` is a trait with a method `inc`, the form `(inc 5)` would otherwise run the prelude's `inc` and print a wrong value. A library that expands but has a type error is set aside like any other broken form.
- **`eval` knows what each macro call at the top level defines, or it runs nothing** (decision rm-05af, option `stop-if-unknown`). The call is misspelled, the macro refuses its arguments, or the macro's own code fails. A call in a library counts the same. With `(defn f (x) (/ x 2))`, `(defrule sig ((t) (type f (fn (t) t))))` and `(sig)`, the form `(f 5)` would otherwise print `2`, though it prints `2.5` once the call is `(sig float)`. A macro of the program that writes a form that is no definition counts the same, because the macro may be the broken part. No list of the names in the call can be complete, because the macro itself can write the name, and a misspelled call has no macro to read. A definition that writes no name where its name belongs, such as `(defstruct 3 :x int)`, stops every form for the same reason. A failed call of a prelude macro counts too if the macro can define something that `eval` cannot read from the call (rm-2bca). `show` and `display` write an `impl`: beside a failed `(show point (p) 3)`, the form `(->point 2)` would otherwise print `(->point :x 2)`, though the `impl` makes it print something else. `->`, `let` or `with-macro-steps` can write a definition that its arguments hold. The prelude lists these macros with `hidden-definers`, beside `definers`, which lists the macros that define a name. Three forms stop nothing by this rule: a failed definition whose name `eval` can read, a failed call of a prelude macro that defines nothing, such as `(when g)`, and a macro call that fails inside a function, which breaks that function.

Three rulings of 2026-12-29 settle what a form reaches when the form that it needs fails before it defines anything:

- **A field** (rm-09e5). A `defstruct` declares each field it writes before any step of it can fail, and counts once for a name that it writes twice. Every use of a field reaches it, such as `(:x p)` and `(assoc p :x 2)`. A name that several forms declare reaches no struct.
- **A case in a pattern** (rm-dfde). A failed `defenum` of the module gives each case name that it writes, and a pattern that writes one of them reaches the `defenum`.
- **An attached form** (rm-a9e4). A `type`, `impl`, `derive`, `text-view` (rm-91e2) or `document` belongs to every subject that its text names, in whatever order its parts stand and even if it is malformed. An `impl` whose trait `eval` does not find and that writes no method that `eval` finds belongs to every trait of the module (rm-9f77).

Three later rulings complete these rules.

**A name that something else has** (rm-295d). A failed form that would define or import a name is reached by each use of that name, even if the prelude or a sound `use` also has the name. With `(defn inc)`, the form `(inc 1)` would otherwise run the prelude's `inc`, though the module means its own.

**A later error** (rm-7a03). An error that `eval` first finds in the rounds after it sets aside a `use` belongs to the form that holds it, as any other error does: `eval` reports it if the evaluated forms reach the form, and prints it as a note otherwise.

**A failed `impl` of a type and a trait from outside the module** (rm-514b). A form can hold a value of a library type without naming the type, through any function of any `use`. With `(use lib point)`, `(use other mk)` and a malformed `(impl show point ...)`, the form `(mk)` would otherwise print `(->point :x 2)`, though the `impl` makes it print something else. So a form that fails and gives, or may give, an `impl`, a `derive` or a `text-view` of a type from outside the module, for a trait from outside the module, belongs to every `use`: each form that uses an imported name reaches it.

- A `use` gives one if its library fails and implements a trait that the library does not define for a type that it does not define. A form that needs an `impl` that such a library lost therefore stops for the error of the library, and `eval` needs no rule for the errors that a lost `impl` causes.
- An `impl` or a `derive` that names no type that `eval` can find may be meant for a type of the module, so it belongs to each of those too. An `impl` of a trait of the module belongs to the trait alone.
- `eval` can then stop a form that does not need the `impl`, which is safer than a wrong value. A form that uses no imported name runs.

## Rejected options and why

- **Set aside one round at a time, as the prompt does:** a chain of definitions costs one full check per link, most of a minute for a 400-link chain on a debug build, and a form that reaches the broken definition reports a missing name in place of the definition's own error.
- **Find the reach from one check, and run without checking again:** the checker gives no typed program to emit when the module has an error, and a definition without an error can carry types that a broken definition decided.
- **Always check only what the forms reach:** a form could print under `eval` what `run` would not, as `(+ big 100)` prints `300` where the whole program overflows.
- **Report nothing about a set-aside definition that the forms do not reach:** an editor that replaces its diagnostics with each reply would lose the broken definition's mark.
- **Report the prompt's `L0249` warning:** its wording names an input and a prompt that `eval` does not have.

## Rule

[docs/language/eval.md](../docs/language/eval.md).
