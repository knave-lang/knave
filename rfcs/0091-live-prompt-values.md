# RFC 0091: A value at the prompt lives until its definition changes

**Status:** Proposed
**Date:** 2026-12-21

## Problem

[RFC 0063](0063-interpreter.md) decision 5 B keeps the prompt's only state a buffer of definitions, as text, and runs the whole buffer again for each expression, now through the interpreter. A `def` whose value is computed runs again in every expression that reads it. This session runs at the prompt of `knave` 0.23.1, which replays through rustc; the interpreter replays the same way:

```text
> (defn noisy (n) (println "computing " n) n)
> (def rate (noisy 2))
> (def price (* 10 rate))
> price
computing 2
20
> price
computing 2
20
```

The user typed `rate` once and sees it computed twice, in the output of inputs that never named it. A `def` that reads a file, asks a server or takes seconds to compute pays that cost on every input that reads it, and its output lands far from the input that wrote it. The owner wants the prompt of babashka: a definition is computed once, and its value stays until it is redefined.

A value that outlives its input raises four questions that the replay never had to answer, because the replay computes every value from the current text:

1. What happens to a value computed from a definition that is then redefined?
2. What happens to a closure that captured a value or called a function that is then redefined?
3. What happens to a value of a struct type that is then redefined?
4. When do a definition's side effects run, and how often?

## Options

### A: keep each value until its own definition is entered again, as babashka does

A `def` is computed when it is entered. Its value stays until the user enters that `def` again. Functions are called through their names, so a call reaches the current function, as through a Clojure var. A value computed from an old definition keeps what it was computed from:

```text
> (defn noisy (n) (println "computing " n) n)
> (def rate (noisy 2))
computing 2
> (def price (* 10 rate))
> (def rate (noisy 3))
computing 3
> price
20
```

`price` reads 20 while the buffer's text says 30. The user must remember which values to enter again, in an order the buffer does not show. A redefined struct type needs two types of one name, as GHCi's `Ghci1.T`, because `karl` keeps a value of the old `user`.

### B: keep each value until a definition it reaches changes

A `def` is computed when it is entered. Its value stays until it, or a definition it reaches, changes. Then the prompt computes it again, in buffer order, before the next input runs. **Every live value is the value the buffer's text gives,** so the prompt prints what replaying the buffer would print, except that each side effect runs once per computation instead of once per read.

### C: replay the buffer for each expression, as RFC 0063 decision 5 B does

The prompt keeps no value. Each expression computes every `def` it reads, as the session in the Problem section shows.

## Recommendation

Option B. It answers all four questions with one rule, the rule a reactive notebook such as Pluto.jl follows: a value is computed again when something it was computed from changes. RFC 0051 already finds each input that no longer checks after a redefinition, so the prompt already knows the reach. Option B adds values to that reach, and adds no second kind of staleness for the user to track.

Option A is the babashka prompt, but its stale values are the problem RFC 0051 removed from the buffer, moved into values. Option C computes every value on every read.

The transcripts below show the prompt that this RFC proposes, which runs through the interpreter.

### 1. Live values

**Every `def` that is not a function holds a live value: the prompt computes it once, when its input joins the buffer, and an expression reads the stored value.** A `def` whose value is a function, and every `defn`, holds no value: a call runs the current definition.

```text
> (defn noisy () (println "computed") 1)
> (def x (noisy))
computed
> x
1
> x
1
```

**The value is computed when the input joins, not when a form first reads it.** A compiled program computes a `def` in a `LazyLock` at its first read. At the prompt, the side effect then prints next to the input that caused it, and a panic rejects that input instead of a later expression. This is a fourth way the prompt differs from a file.

A `do` that defines several values computes them in source order. An expression never changes a live value: a `def` holds one value for the whole program, and a use only borrows it (`L0503`).

### 2. What a value reaches

**A value reaches every definition that its checked expression names, and every definition that those reach, in the checked buffer.** The reach covers:

- the functions it calls and the `def`s it reads, through every function body on the way;
- the types and traits that its expression and those bodies name, and the types in its inferred type;
- the impl that the type stage selected at each trait call, as RFC 0063 pull request 2 records it;
- the macros that its expansion and those bodies called.

**A definition changes when an input enters it, when a module file changes so that its expansion differs, or when the prompt computes its value again.** Entering the same text again is a change, because a `def` such as `(def started (now))` gives a new value each time.

### 3. Dependents of a redefined definition

**After an input joins, the prompt computes again, in buffer order, every live value that reaches a definition that changed.** A value computed again is itself a change, so values that read it follow in the same pass. Buffer order puts each value after the definitions it reads, because the prompt checks each definition when it is entered.

```text
> (defn noisy (n) (println "computing " n) n)
> (def rate (noisy 2))
computing 2
> (def price (* 10 rate))
> price
20
> (def rate (noisy 3))
computing 3
> price
30
```

A dependent that no longer checks is set aside before any value is computed, by RFC 0051's loop, and gets its `L0249`. Only the dependents that still check are computed again.

### 4. Closures that captured an old definition

**A closure refers to a global definition by name and captures only locals.** At the prompt, only a live value outlives an input, so a closure from before a change survives only inside a live value. By rule 3, that value is computed again when anything its closure reaches changes, so no closure built from an old definition survives the change.

A closure that calls a global function or reads a global value reaches it and sees the new definition. Here `scale` is a function, so it holds no value:

```text
> (def factor 2)
> (def scale (fn (n) (* n factor)))
> (scale 5)
10
> (def factor 3)
> (scale 5)
15
```

A closure that captured a local made from a global is rebuilt. Here `scale` holds a closure that `multiplier` built, and the closure captured `k`, a copy of `factor`:

```text
> (defn multiplier (k) (fn (n) (* k n)))
> (def factor 2)
> (def scale (multiplier factor))
> (scale 5)
10
> (def factor 3)
> (scale 5)
15
> (defn multiplier (k) (fn (n) (+ k n)))
> (scale 5)
8
```

Under option A, both of the last two `(scale 5)` would print 10, because the closure keeps the `k` it captured and the code `multiplier` returned.

### 5. Values of a redefined struct type

**A value whose expression or inferred type reaches a struct type is computed again against the new type, or set aside by RFC 0051 if it no longer checks.** No value of an old type survives, so the prompt never holds two types of one name.

```text
> (defstruct user :name str :age int)
> (def karl (->user :name "Karl" :age 30))
> karl
(->user :name "Karl" :age 30)
> (defstruct user :name str :age i32)
> karl
(->user :name "Karl" :age 30)
> (defstruct user :name str :age i32 :email str)
warning[L0249]: set aside `karl` after `<input 5>`
 --> <input 2>:1:11
  |
1 | (def karl (->user :name "Karl" :age 30))
  |           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ each missing field needs a value
  |
  = note: error[L0409]: missing field `email` in `user`
  = help: enter `karl` again to use it
  = note: run `knave doc L0249` for an explanation
```

After `<input 4>`, `karl` is a new value whose `:age` is an `i32`. The same holds for an enum, a trait and an impl: a value that reaches one is computed again when it changes.

### 6. Definitions with side effects

**A value's side effects run each time the prompt computes it: once when its input joins, and once more each time rule 3 computes it again.** Reading a value runs nothing.

```text
> (defn noisy () (println "computed") 1)
> (def x (noisy))
computed
> x
1
> x
1
> (def x (noisy))
computed
> (defn noisy () (println "computed again") 2)
computed again
> x
2
```

The last definition changes `noisy`, which `x` reaches, so the prompt computes `x` again and its side effect runs again. **The output of a value computed again follows the new input's own output, in buffer order.** A side effect is never undone: a rejected input or a set-aside value leaves its printed lines and its written files as they are.

**A panic or an exit while the new input's own value is computed rejects the input,** as an error located at the new input does: the prompt prints the panic as an expression's panic prints, then a note, and keeps the buffer and every live value as they were.

```text
> (defn ratio (a b) (/ a b))
> (def share (ratio 10 0))
thread 'main' panicked at <input 1>:1:19:
attempt to divide by zero
note: the program exited with code 101
note: `<input 2>` did not join the buffer
```

**A panic or an exit while a dependent is computed again sets that dependent aside with `L0249`,** labeled at its value, with the panic message as a note. The prompt then runs RFC 0051's loop again, which sets aside each input that read the dependent, and goes on with the values that remain.

```text
> (defn ratio (a b) (/ a b))
> (def total 12)
> (def n 4)
> (def mean (ratio total n))
> (def n 0)
warning[L0249]: set aside `mean` after `<input 5>`
 --> <input 4>:1:11
  |
1 | (def mean (ratio total n))
  |           ^^^^^^^^^^^^^^^ panicked while computed again
  |
  = note: attempt to divide by zero
  = help: enter `mean` again to use it
  = note: run `knave doc L0249` for an explanation
```

The new input wins over the value that broke, as it wins over a value that no longer checks in RFC 0051.

**Ctrl-C while a value is computed** stops it, prints `interrupted`, and rejects the input: the buffer and every live value stay as they were before the input. The prompt computes the new values beside the old ones and swaps them in only when the pass ends.

### 7. Module files that change on disk

**Before an input runs, the prompt computes again each live value that reaches a module definition whose expansion changed on disk.** An expression may do this too, since it changes values and not the buffer, so RFC 0051's rule that an expression never changes the buffer holds. If such a value panics while an expression computes it again, the expression runs nothing, prints the panic, and gets RFC 0051's help `enter a definition to set aside the inputs that no longer check`.

### 8. Inputs that take the compile path

RFC 0063 decision 3 and RFC 0065 compile an input that reaches a crate or a user's `rust` template, in a separate process. A live value cannot cross into that process.

- **A `def` that reaches one holds no live value.** Each expression that reads it computes it, as today, and its input gets one `note` when it joins, which names the crate or the template and says that each read computes it again.
- **An expression that takes the compile path computes every value it reads in its own process,** as today, so their side effects run again. Its compile-path note names those values.

This limit ends when RFC 0064 lets the interpreter call compiled crate bindings.

### What does not change

- RFC 0051's buffer, its check after each definition, its loop, `L0249` and its records of names. Live values sit beside the buffer, and the buffer stays the statement of what the prompt holds.
- `knave eval`: nothing persists between two calls.
- A live value holds its memory until it is set aside or replaced. The prompt sets no cap.

### Prior art

| System | A value computed from a definition that is then redefined |
| --- | --- |
| babashka and Clojure | A `def` is evaluated once. A call goes through a var, so a caller sees the new function, but a value computed from an old one keeps it. `defonce` keeps a value even when its `def` is entered again. ([vars](https://clojure.org/reference/vars), [babashka book](https://book.babashka.org/)) |
| GHCi | An earlier binding keeps its value and its old types, printed as `Ghci1.T`. |
| Jupyter | A cell runs when the user runs it. Nothing tracks which cells depend on another. |
| Pluto.jl | A changed cell runs again with every cell that depends on it, and a cell's globals are deleted when its definition is removed. ([reactivity](https://plutojl.org/en/docs/reactivity/)) |

Option B is Pluto's rule applied to the prompt's buffer, with RFC 0051's warning in place of Pluto's silent deletion.

## Decisions for the project owner

1. **The model of live values.**
   - A: a value stays until its own `def` is entered again, as babashka does.
   - B: a value stays until it, or a definition it reaches, changes.
   - C: no live values, as RFC 0063 decision 5 B does today.
   - Recommendation: B. Every value matches the buffer's text, and a redefined struct needs no second type.
2. **When a value is first computed.**
   - A: when its input joins the buffer.
   - B: when a form first reads it, as a compiled program's `LazyLock` does.
   - Recommendation: A. Its output and its panic belong to the input that wrote it. Under B, `computed` prints in the middle of a later expression's output, and a panic fails an expression that the user typed correctly.
3. **A dependent that panics while computed again.**
   - A: set it aside with `L0249`, and the new input joins.
   - B: reject the new input, as for a panic in its own value.
   - Recommendation: A. RFC 0051 lets the new input win over an earlier input that breaks, and a panic is one more way to break. Under B, a user who sets `n` to 0 must first enter `mean` again in a form that does not divide.
4. **A `def` that reaches a crate or a user's `rust` template.**
   - A: it holds no live value, and its input gets a note, until RFC 0064.
   - B: the prompt rejects such a `def`.
   - Recommendation: A. The `def` works under every command, and only its cost differs.

## Decision

Pending the project owner's decision.

## Rejected options and why

- **A: keep each value until its own `def` is entered again:** a value can disagree with the buffer's text, and a redefined struct type needs two types of one name, which RFC 0051 rejected as option C.
- **C: replay the buffer for each expression:** each read runs the value's side effects and pays its cost again, and the output lands under the wrong input.
- **Mark a value stale and compute it at its next read:** its side effects then run inside an unrelated expression, the fault that rule 1 removes.
- **Compute again only the values that name a changed definition directly:** a value that reaches it through a function body, such as `price` through a `total-price` function, would keep its old value.

## Rule

[docs/language.md: The prompt](../docs/language.md#the-prompt), written by the build that lands this RFC. It amends RFC 0063 decision 5 B: the prompt keeps the buffer of RFC 0051 and runs only the new input's values, the values that rule 3 computes again, and each expression, through the interpreter.
