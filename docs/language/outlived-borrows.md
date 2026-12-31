# Outlived borrows

## Values that a borrow outlives

A borrow that is still in use after its value is dropped is an error, `L0525`. The value is a `local` of a block that ends, a `match` binder, or a temporary.

The error follows the borrow through the result of a function or of a closure bound by a `local`, and names the parameter that the result borrows from.

`check` follows the borrows inside the value of a `def` as it follows those of a function. A `match` arm in the value of a `def` always drops the name that it binds at its end.

A borrow that the function itself returns is `L0510` instead, where `docs/language/borrows-of-locals.md` says that `check` reports it.

A temporary is dropped at the end of the statement, the condition or branch of an `if`, the `match` arm, the first values of a `loop` or the `recur` that builds it, unless an `owner` keeps it, as `docs/language/loans.md` says.

The `owner` that a statement of a block needs is dropped at the end of that block, even when a `local` binds the block. So `(local names (do (local seen (vec "Bo")) (extend! seen (split (shown (as-str (str "Zoe"))) ",")) seen))` with a later `(len names)` is an error.

A `loop` keeps a temporary that Rust extends to the `let` of a first value, as in each of these:

- `(loop (name (ref (str "Zoe"))) ...)`
- `(loop (left (:left (make-duo))) ...)`
- `(loop (name (at (vec (str "Zoe")) 0)) ...)`

A sole `match` arm that always matches emits a `let`, so a temporary of the matched value is dropped before the arm runs, as in `(match (peek (if on 7 n)) (number ...))`.

The temporary lives on where Rust extends it to that `let`, as in `(match (ref (str "Zoe")) (name ...))`. It also lives on where an `owner` keeps it, as [matched-temporaries.md](matched-temporaries.md) says of `(match (shown (as-str (str "Zoe"))) (name ...))`.

A value that Rust makes a constant lives for the whole program, so no borrow of it is an error. `check` reports a borrow of an unnamed temporary only when Rust certainly makes no constant of it: rustc alone checks a borrow of `(vec)` in `(match (size (vec)) (sizes ...))`.

The value of a `match` with several arms and the last step of a function or a `loop` that repeats declare no `owner` around them, so an `owner` that they need is dropped with the value. So `(match (some (longer (shown (as-str (str "Zoe"))) "z")) ((some q) (println q)) (none (println 1)))` is an error.

When a call changes a value that a later argument reads, each argument up to that one, except a changed value, binds in a `let` first, so a temporary of such an argument is dropped at the end of that `let`, unless an `owner` keeps it or Rust extends it to the `let`.

So `(println (len (kept! seen (shown (as-str (str "Zoe"))) (len seen))))` is an error when `kept!` changes `seen` and gives its second argument back.

A name that a `match` arm binds is dropped at the end of its arm.

When the emitted Rust declares that name before its statement, as `docs/language/loans.md` says, the name lives until the end of the statement or as long as the `local` that the statement binds. So `(println (match (str "tt") (y (shown (as-str y)))))` runs, and `(push! seen (match (str "tt") (y (shown (as-str y)))))` with a later `(len seen)` is an error.

A `recur`, and a call that a function makes to itself as its last step, drops every `local` and every temporary of the turn it ends.

## Borrows that a written type ties

The written type decides which arguments a result borrows from, for a `rust` template as for a function. The text of the template does not count, even when it drops the argument.

So `(push! seen (last-of (as-str own) "Di"))` is an error when `own` is dropped before a later `(len seen)` and `last-of` is this template, whose type says that the result may borrow from either argument:

```knave
(def last-of
  (rust "{{ let _ = {0}; {1} }}"
    (where (a) (fn (a a) a))))
```

A type with one borrow, such as `(fn ((ref str)) (ref str))`, ties the result to that borrow in the same way.

A type with two type parameters or two lifetimes says that the result borrows from the second argument alone, so the same `push!` runs:

```knave
(def last-of
  (rust "{{ let _ = {0}; {1} }}"
    (where ('a 'b)
      (fn ((ref 'a str) (ref 'b str))
        (ref 'b str)))))
```

A type parameter of a function ties in the same way when a call fills it with a type that holds a borrow, whether the program writes the type or `check` infers it. So `(push! seen (last-of (as-str own) "Di"))` is an error for `(type last-of (where (a) (fn (a a) a)))` and `(defn last-of (x y) y)` too.

A result that holds no borrow, such as a `string`, ties to no argument.

## Borrows still in use

The borrow is still in use in each of these cases:

- the block, branch or arm gives the borrow to the code around it: `(println (if on (shown (as-str (str "Zoe"))) "none"))`
- a `recur` that changes several values gives a borrow of a temporary to one of them, even one that the program never reads
- a call that a function makes to itself as its last step gives the borrow to a parameter, even one that the function never reads
- `push!`, `extend!`, `set!`, a `recur` or a call of a function stores the borrow in a value that the program reads later: `(do (local own (str "Zoe")) (push! seen (shown (as-str own))))` with a later `(len seen)`
- a call of a `rust` template that stores an argument puts the borrow in a vector that the program reads later

A `rust` template stores an argument when all of these hold:

- its result is `unit`
- it takes a `mut` borrow of a vector whose items hold a borrow
- the argument is an item, a value that holds items, or an iterator of items
- its text calls a method on the vector's placeholder and passes the argument's placeholder alone, as `{0}.push({1})` does

So `{0}.retain(|item| *item != {1})`, `{0}.contains(&{1})` and `{0}.join({1})` store nothing, and their argument may be dropped after the call.

An `extend!` that copies items out of a vector stores the borrows that the items hold, not a borrow of the vector. So `(do (local others (vec "Bo")) (extend! seen others))` runs.

A borrow that a block gives to nothing, a borrow of a `local` in any other value that the program never reads again, and a borrow in a `local` that a later `set!` replaces before the next read are no error.

Code after a call whose template is one `panic!`, `todo!`, `unimplemented!` or `unreachable!`, or one call of `std::process::exit` or `std::process::abort`, never runs, so no borrow there is an error.

Rust copies the inner borrow out of a borrowed element or field where a written type names that inner borrow, so the container may be dropped. The block, branch or arm that gives the borrow may stand inside others. Each of these has a written type:

- a parameter of a function, a trait method or a closure
- a field of a struct and the payload of a case
- a `local` with a written type, and `the`

So `(->tag :label (do (local names (vec "Zoe")) (at names 0)))` runs when the field `:label` is a `(ref str)`.

Without a written type the borrow stays a borrow of the container, so `(local kept (some (do (local names (vec "Zoe")) (at names 0))))` with a later read of `kept` is an error.

## Borrows that `check` does not follow

rustc checks these borrows, and `check` does not follow them:

- a borrow that a closure stores in a value it captures
- a borrow that a function, or a closure bound by a `local`, stores in its own parameter, as `(local add (fn ((v (mut (vec (ref str)))) (x (ref str))) (push! v x)))` and `(defn keep (seen) (push! seen (shown (as-str (str "Zoe")))))` do
- a borrow that a `rust` template stores in another way than the rule above, such as in a map, under `&`, in a closure of its text, or while it returns a value
- a borrow in an iterator that `extend!` takes from a `map`, from a function of the program, from a `local`, or from a call with two borrowed arguments, such as `split` with a borrowed text and a borrowed pattern
- a borrow of a temporary that the value of a `def` itself keeps, unless a block of that value builds the temporary, as in `(def names (vec (shown (as-str (str "Zoe")))))`
- a borrow of a temporary in the value of a `def`, when a template that binds its arguments takes the borrow and no block of that value holds the call, as in `(def size (len (longer (shown (as-str (str "Zoe"))) "z")))`
- a borrow of a value built only from literals that a closure bound by a `local` gives to another `local`, as in `(local kept (id-in (->held :id 1)))`, when the block does not give `kept` to the code around it
- a borrow stored through a `local` that holds a `mut` borrow
- a borrow of a temporary or of another `local`, when a template that binds its arguments takes the borrow and gives its result to a closure bound by a `local`, as in `(g (longer (as-str (str "Zoe")) "z"))` with `(local g (fn ((s (ref str))) s))`
- a borrow of a `local` of an inner block, when a `local` holds the borrow and a closure bound by a `local` takes it, as in `(g k)` with `(local k (do (local own (str "Zoe")) (as-str own)))` and the same `g`
- a borrow that the result of a trait method gives back, as in `(push! seen (naming-of counter (as-str own)))`
- a borrow of a temporary in a `local` with a written type, when the value calls a template that binds its arguments and whose text ends in a method call without arguments, such as `{1}.trim_start_matches({0}).trim()`, and a block gives that `local` to the code around it
- a borrow that `collect` puts in the vector it builds
- a borrow that a struct in a `local` held before a `set!` replaced the struct, which rustc still counts
- a borrow of a name that itself holds a borrow, when a closure captures the name
- a borrow that a `local` holds in a field or a half, when a closure reads it there, as `(fn (n) (+ n (len (:text held))))` does with a `held` that is dropped first
- a borrow of a temporary that is itself a borrow, such as `(ref (as-str own))`
- a borrow that `ref` takes again of a value read with `deref`, as `(ref (deref (same (ref (->held :id 1)))))` does
- a borrow read from a field of a struct that the same expression builds, inside another such read, when a block of several steps binds it to a `local` and gives that `local` to another, as in `(local kept (do (println "x") (local lent (:lent (->holder :lent (:lent (->holder :lent (ref (->held :id (len "ab")))))))) lent))`
- a borrow that one parameter lends to another in a function that also stores into the lending parameter

A closure in one of the cases that `docs/language/closure-results.md` lists needs a borrow that outlives the function, so a call that gives it a shorter borrow gets `L0512` instead, unless the borrow is in the list above.
