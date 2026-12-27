# Closure choices

## The rule

A choice is an `if` or a `match` whose branches or arms give functions, or values that hold functions.

A choice that the emitted Rust holds compiles only when Rust gives both functions one type, which needs the same parameter types in the emitted Rust, a borrow or a value included.

The check reports a choice as `L0523` only when it is certain that Rust cannot join the two functions, so another choice can still fail in rustc.

`(defn picked (flag v) (if flag (fn (y) (+ v y)) (fn (y) (- v y))))` is `L0523`.

The compiler never adds a `Box` to join two types.

## The type of each function

A closure that captures a value has a type of its own, even beside a closure with the same text.

A named function, or a closure that captures nothing, can become a `fn` pointer with the parameter types and the result type of its emitted Rust.

A call of a trait method passes each argument on, so with `(deftrait aged (age (fn ((ref self)) int)))`, the closure `(fn () (age year))` captures `year`.

A closure captures nothing for the name of a `let` closure that emits as [a function beside its uses](closure-results.md#the-function-beside-its-uses), because the emitted Rust calls a function there.

So with `walk` from that section, the closure `(fn () (count (walk "abc")))` captures nothing, while `(fn () (+ year (count (walk "abc"))))` captures `year`.

A function-typed parameter of a named function has a type of its own, unless the body stores it in a field or a payload whose type holds a function type, which makes it a `fn` pointer.

A function-typed parameter of a closure is a borrowed trait object where [closure parameters](closure-parameters.md) says so, and a `fn` pointer elsewhere.

So with `(defn two () 2)`, the choice in `(let (p (fn (f) ((if flag f two)))) (p (fn () 1)))` is `L0523`.

A pattern borrows a function out of a parameter that the compiler emits as a reference, and a borrowed function has another type than the function itself.

So with `(defn next () 2)`, the inner choice in `(defn pick (flag o) (match o ((some g) ((if flag g next))) (none 0)))` is `L0523`.

If the result type of a named function is a function type, the function that a call of it returns has a type of its own, for each called function and for each set of type arguments that Rust gives the call.

So with `(defn counter (items) (fn () (len items)))`, a call that passes a `(ref str)` beside one that passes a `string` is `L0523`.

A constructor such as `->shelf` keeps the type parameter of its struct where a second function reaches the field, as [shared functions](shared-functions.md) says, so most functions that capture nothing can still become a `fn` pointer after they come out of the struct.

So with `seven` and `eight` two named functions, the choice in `(match (->shelf seven 0) ((shelf :item item :size _) ((if flag item eight))))` compiles, while `(if flag item (fn () year))` is `L0523`.

In these cases, Rust cannot join the function that comes out of the struct with a second one, so the choice is `L0523`:

- the result of the function is a function or an iterator, or holds one, as in `(->shelf (fn () (fn () 3)) 0)`, because Rust does not let a program name the type of a closure
- one of the two functions changes a parameter that has no written type, such as `(defn raise! (n) (set! n (+ n 1)))`, because it takes a mutable borrow
- one of the two functions is read from a field with a written function type, because it is a `fn` pointer already

The check does not know which functions a `vec` or a `hash-map` holds. So if a constructor takes one that is not empty, the function that comes out counts as one with a type of its own, and `(if flag (give) (->shelf (vec eight) 0))` with `(defn give () (->shelf (vec seven) 0))` is `L0523`. An empty one, such as `(vec)` or `none`, holds no function, so `(if flag (give) (->shelf (vec) 0))` compiles.

A named function that changes a `string`, a `vec` or a struct can still join, because the compiler passes it inside a closure.

A closure that returns a borrow of its parameter, such as `(fn ((text (ref str))) text)`, can join too.

A call of a function inside its own body gives the type that the function returns, when the call is the last thing that the body does and passes on the same function parameters.

Two functions that call each other return two types, so with `(defn even (n) (if (= n 0) (fn () n) (odd (- n 1))))`, where `odd` calls `even` in the same way, the choice in each function is `L0523`.

A function that comes out of a call of a function value is a `fn` pointer, when the function value is a parameter, a field, a local with a written type or itself the result of a call.

So with `make` a parameter of type `(fn (int) (fn () int))` and `year` a captured local, `(if flag (make 1) (fn () year))` is `L0523`.

## Choices that compile

Each program is a run fixture under `tests/fixtures/run/`.

Two closures that capture nothing, in `choice_of_closures_that_capture_nothing.knv`:

```knave
(defn main ()
  (let (flag (= 1 1))
    (println ((if flag (fn () 1) (fn () 2))))))
```

The same closure in both branches, in `choice_of_the_same_closure.knv`:

```knave
(defn main ()
  (let (year 2019
        make (fn () year))
    (println ((if (> year 2000) make make)))))
```

Two parameters that the body stores in a field, in `choice_of_stored_parameters.knv`:

```knave
(defstruct counter
  :next (fn () int))

(defn chosen (flag (left (fn () int))
                   (right (fn () int)))
  (->counter (if flag left right)))

(defn main ()
  (println ((:next (chosen true (fn () 1) (fn () 2))))))
```

Two parameters of a closure that a `let` binds without a written type, in `choice_of_parameters_of_a_let_closure.knv`:

```knave
(defn main ()
  (let (year 2019
        pick (fn (left right)
               ((if (> year 2000) left right))))
    (println (pick (fn () year) (fn () 1)))))
```

Two functions that a pattern borrows out of parameters, in `choice_of_borrowed_functions.knv`:

```knave
(defn this-year () 2019)

(defn last-year () 2018)

(defn show-one (flag left right)
  (match left
    ((some make)
     (match right
       ((some made) (println ((if flag make made))))
       (none (println 0))))
    (none (println 0))))

(defn main ()
  (show-one true (some this-year) (some last-year)))
```

A closure beside a call of the enclosing function that is the last thing that the body does, in `choice_of_a_closure_or_a_tail_call.knv`:

```knave
(defn down (n)
  (if (= n 0) (fn () n) (down (- n 1))))

(defn main () (println ((down 3))))
```

A call of a function value beside a closure that captures nothing, in `choice_of_a_function_value_call.knv`:

```knave
(defn show (flag (make (fn (int) (fn () int))))
  (println ((if flag (make 1) (fn () 5)))))

(defn main ()
  (show true (fn (by) (fn () 3))))
```

Two calls to which Rust gives the same type arguments, because the compiler emits `items` as a reference, in `choice_of_calls_that_lend_and_borrow.knv`:

```knave
(defn counter (items)
  (fn () (len items)))

(defn main ()
  (let (spare (vec 4 5 6)
        lent (ref spare))
    (println ((if (> (len spare) 2)
                (counter lent)
                (counter spare))))))
```

## What the check follows

The check can follow a function through a `let`, a pattern, a field, a call of a generic function and a value such as a `pair` or an `option` that holds it.

It can also follow a function that `try` takes out, that `assoc` keeps in a struct, that `set!` gives to a local or to a part of a local that held none, or that `recur` gives to a loop parameter that started with none.

It can follow a `set!` or a `recur` that comes after the choice, because the local has one type.

## Rust that the program writes

The check does not read the text of a `rust` template that the program writes, so the check is certain of nothing that the template does with an argument.

The rule is the same for a template that a `def` names and for an inline template.

The check stays silent for each of these:

- a choice inside an argument of the template, as in `(run (if flag (fn () year) (fn () 6)))` with `(def run (rust "{0}()" (fn ((fn () int)) int)))`
- a choice of a closure whose only outer value goes to such an argument, as in `(if flag (fn () (seven year)) (fn () 6))` with `(def seven (rust "7" (where (a) (fn (a) int))))`
- a choice of a function that comes out of a call of the template, alone or in a value that holds it, as in `(if flag (emptied (some f)) (some g))` with `(def emptied (rust "{0}.and(None)" (where (a) (fn ((option a)) (option a)))))`
- a choice of values of a type whose Rust the program writes, as in `(if flag (mark f) (mark g))` with `(deftype (tag a) (rust "i64 /* {0} */"))` and a function `mark` that returns a `(tag a)`
- a choice of two calls of one function that returns a closure, where the calls differ only in such a type, as in `(if flag (keep (to-meters 1)) (keep 2))` with `(deftype meters (rust "i64"))`

Where Rust cannot join the two functions, rustc reports `E0308`.

A closure that also uses an outer value elsewhere captures that value, so `(if flag (fn () (+ (seven year) year)) (fn () 6))` is `L0523`.

## Choices that the check does not report

The cases that follow are examples, not the full set.

The check stays silent for each of these, and where Rust cannot join the two functions, rustc reports `E0308` unless the case names another code:

- a named function that borrows its argument beside a function that takes it by value and captures nothing, as in `(if flag size keep)` or `(if flag size (fn (w) (+ 1 (len w))))` with `(defn size (v) (len v))` and `(defn keep (v) (let (w v) (len w)))`, when the choice is called with a `(vec int)`
- a call of a function inside its own body that is not the last thing that the body does, when the compiler emits a parameter of the function as a reference, as in `(defn acc (n x) (let (r (if (= n 0) (fn () n) (acc (- n 1) x))) (println (len x)) r))`, which is `E0792`
- a call of a function inside its own body that passes on a different function, as in `(defn give (n (f (fn () int))) (if (= n 0) f (give (- n 1) (fn () n))))`
- a call of the function that holds the choice beside a function that it does not return, as in `(defn down (n) (println ((if (> n 0) (down (- n 1)) (fn () 1)))) (fn () n))`
- a choice inside an argument of `hash-map` or `sorted-map`, or a closure whose only outer value goes to one, as in `(hash-map 1 (if flag (fn () year) (fn () 6)))`, because each expands to a template with a block
- two iterators whose closures differ
- a function that comes out of a `vec`, as in `(match (pop! makers) ((some make) (if flag make g)) (none g))` with `makers` bound to `(vec f)`, and `f` and `g` two closures that capture
- a function that a call such as `push!` puts into a value
- two values such as `(some (fn () 1))` and `(some (fn () 2))` that hold different named functions or closures that capture nothing, because a written type can still make those one type
- such a value beside one from a call that takes a borrow or from a call of a function value
- the result of a call of a closure that an earlier choice gives, such as `(make 1)` with `make` bound to `(if flag (fn (k) (adder k)) (fn (k) (adder 4)))`, where `adder` returns a closure
- two calls that pass different functions to a function that returns a closure, where each passed function captures nothing or is a `fn` pointer, because a binding with a written type can make those one type
- a function that comes out of a local with no written type before a later `set!` fills the local, beside a plain function, because rustc gives the local the type of that one function and refuses the `set!`
- a `let` that binds a `pair` holding a capturing closure `f`, both as `(pair 1 f)` and as `(if flag (pair 1 f) (pair 2 f))`, because the emitted `let` has a type with a `fn` pointer
- a `let` with a written function type whose value is a closure that captures, as in `(let ((f (fn () int)) (fn () n)) f)`, or a choice that gives such a closure or one that a call returns
