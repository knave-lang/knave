# Temporaries

## How long a temporary lives

A temporary is a value that your program builds without binding it to a name, such as `(str "zz")` in `(as-str (str "zz"))`. It lives as long as anything uses it.

A name that borrows a temporary keeps it alive until the name is no longer used, in every form that binds a name.

Those forms are `let`, `local`, `let-match` and a `match` of one arm, a `loop` binder's start, and the argument of a closure called where it is written.

You never need to bind a temporary first to make a borrow of it last, with six exceptions.

The first exception is a call that stores a borrow of a temporary in another name and returns a value that holds no borrow.

So with `(defn add! (v g) (push! v g) (len v))`, `(let (x (add! v (as-str (str "zz")))) (println x (len v)))` is a rustc error, E0716, and `(let (text (str "zz")) ...)` around the call fixes it.

The second exception is an iterator that borrows a temporary and whose items hold no borrow.

So `(let (it (chars (as-str (str "ab" n)))) (println (count it)))` is a rustc error, E0716, and `(let (text (str "ab" n)) (let (it (chars (as-str text))) (println (count it))))` avoids it.

The third exception is a body that stores the bound name in an outer local, because an `owner` ends with the form that binds the name.

So `(let (kept (vec)) (let (g (as-str (str "zz"))) (push! kept g)) (println (len kept)))` is a rustc error, E0597, and `(let (text (str "zz") kept (vec)) ...)` around both forms fixes it.

The fourth exception is a `loop` that gives out a borrow of a value that a call makes, such as a new text or a lock guard.

So `(let (t (loop (i 0) (if (< i 1) (recur (+ i 1)) (as-str (str s "z"))))) (println t))` is an error, `L0510`, and `(let (z (str s "z")) ...)` around the loop fixes it.

The fifth exception is a `rust` template that calls a method that may give a value, as described below, under a `deref`, or in a struct outside `let` and `local`.

So with `(def copied (rust "{0}.clone()" (where ('l a) (fn ((ref 'l (ref 'l a))) (ref 'l a)))))`, a name of `(deref (ref (copied (ref (peek (lock-it c))))))` is a rustc error, E0716, and `(let (lock (lock-it c)) ...)` around the form fixes it.

The sixth exception is a `deref` that copies a borrow out of a temporary.

So `(let (t (deref (ref (as-str (str "zz"))))) (println t))` is a rustc error, E0716, and `(let (text (str "zz")) (let (t (deref (ref (as-str text)))) (println t)))` avoids it.

A temporary that does something when dropped, such as a lock guard or a buffered file, is released at the end of the statement that builds it when nothing the form binds can still use it.

So a lock that you do not keep is released at once, and a lock that a name still borrows stays held while the name is in use.

When the compiler cannot be sure, it keeps the temporary.

Borrowing shows only where no compiler could keep a value alive without copying it: a borrow that must outlive the function that builds the value, and a change to a value during a borrow.

## When a temporary is released

The compiler releases a temporary that does something when dropped only when each name that the form binds either has a type that holds no borrow, or has no use that its first value can reach and has a drop that cannot read the borrow.

A call can also store the borrow in another name, as `(push-view! v (peek (lock-it c)))` does when `push-view!` pushes its second argument to `v`. The temporary then stays while `v` is in use, even when nothing uses the call's result.

The compiler follows the borrow through each pair, variant and struct that is built on the way to the name, and counts only the parts whose type can carry the borrow.

So reading `second` of `(pair (peek (lock-it c)) name)` releases the lock, and so does a read of the other field of a struct.

A value built in place lives as long as a borrow that points into it, and so does each temporary that its parts borrow.

So `(as-str (:r (->duo :l (peek (lock-it c)) :r (str "zz"))))` keeps the lock while the text is in use, because the text's struct also borrows the lock.

In `let` and `local`, a part whose type can hold no borrow, such as a number, keeps no other part's temporary, unless the value's drop may read it. So `(ref (second (pair (peek (lock-it c)) 5)))` releases the lock.

A part that is a borrow of something else does not point into the value. So `(trim (:r (->duo :l (peek (lock-it c)) :r name)))` releases the lock when `name` is a `(ref str)`.

So does a pattern: `(let-match ((pair _ k) (pair (peek (lock-it c)) name)) ...)` releases the lock before the body, whatever `k` holds.

The same holds for a call whose signature names the lifetime of each part of its parameter or its result.

With `(type split (where ('a 'b) (fn ((ref 'a guard) (ref 'b str)) (pair (ref 'a guard) (ref 'b str)))))`, `(let-match ((pair _ b) (split (lock-it c) name)) ...)` releases the lock.

A `match` of several arms lends the borrow to its result only when some arm's value can hold it, so a `match` whose arms return text literals releases the temporary that it reads.

The drop of an iterator that the prelude builds, such as `(iter v)`, `(enumerate v)` or `(map it f)`, reads nothing when nothing it is built from has a drop that can. So a name of one that nothing uses releases the lock that its items borrow, also inside a pair or an option.

The compiler cannot see what a program's own Rust type does when it is dropped. So a name of a program's own `deftype` that borrows a lock keeps the lock until the form ends, even when nothing uses the name.

The same holds for an iterator that a program's `rust` template returns, and for one whose closure holds the lock. To release the lock, write the value as a statement before the form in place of the unused name.

A replacement of the whole name with `set!`, and a `recur` that passes a `loop` binder on unchanged, are not uses.

A use that a replacement of the whole name precedes on every path reads another value. So `(let-match ((pair h k) (pair (vec (peek (lock-it c))) 2)) (set! h (vec)) (println (len h) k))` releases the lock before the body.

These uses still count: a read after a `set!` in one branch only, a read that a loop can run before the `set!`, a read in the new value itself, and a closure that captures the name before the `set!`. A `set!` of one field replaces only that field, so it is a use of the name.

A branch that never goes on reaches no later use, so it need not replace the name. With `(def die (rust "panic!(\"{{}}\", {0})" (fn ((ref str)) unit)))`, a read after `(if yes (set! h (vec)) (die "x"))` reads only the new value.

A call of a `rust` template never goes on when each path through its text ends in one of these: a `return`, a `loop` that nothing breaks, a call of `panic!`, `unreachable!`, `todo!` or `unimplemented!`, or a call of `std::process::exit`, `std::process::abort` or another standard function that never returns.

A `defn` that panics counts as one that goes on, because Rust gives it the type `()`.

A `set!` inside an argument of a `rust` template replaces the name when the text evaluates the argument on every path that goes on. So `{{ let first = {0}; first + {1} }}`, `({0} | {1})` and `println!("{{}}", {0})` replace it, and so does a text that writes the argument in each branch of an `if`.

The text may skip an argument in a closure, on the right side of `&&` or `||`, in the body of a `while` or a `for`, in one branch only, or after a `break`. It may also skip one in `debug_assert!` and in the message of `assert!`. Then the `set!` counts as one in one branch only.

A later argument that the text may evaluate without the `set!` still reads the first value, even when that path never goes on. So `{{ if {0} {{ {1} }} else {{ std::process::exit({2}) }} }}` keeps the temporary for a read in `{2}`, and a read after the call reads the new value.

The compiler knows the macros of the standard library and no other macro. So a `set!` inside an argument of `other::run!({0})` keeps the temporary, even when that macro always evaluates its argument, and a loop that takes the same lock again in its body waits forever. Write the `set!` before the call to release the lock.

When a later value of the name is stored in a name that is already in use, as `(push! v h)` does after the `set!`, Rust gives both values one lifetime, so the temporary stays. The same holds for a parameter that a passed closure replaces and returns.

An argument that a call's signature certainly leaves out of its result lends nothing to the result, as the first argument of `(type pick (where ('a 'b) (fn ((ref 'a guard) (ref 'b str)) (ref 'b str))))`.

The compiler reads that from the signature that it emits for a function, and from the written type of a `rust` template, whether a `def` names the template, the call writes it, or a macro such as `vec` expands to it.

A written type that ties the result to an argument keeps the argument, even when the text does not. So with `(def nm (rust "{{ let _ = {0}; \"a b\" }}" (fn ((ref guard)) (ref str))))`, a name of `(nm (lock-it c))` keeps the lock while the name is in use.

A type that names two lifetimes, `(where ('a 'b) (fn ((ref 'a guard)) (ref 'b str)))`, releases it.

Such an argument's temporary is released when the call's code ends, before the body of the form that binds the result. So the Rust text of a template can use the argument until the text ends.

A method that a template calls on its argument, as `{0}.clone()`, may give a value where the written type names a borrow, when the argument's type is a borrow of a borrow, or a borrow of the result's own type that is no `str` or slice.

So `let` and `local` keep its temporary until the form ends, even when nothing uses the name.

The same signature tells whether a call can store the argument in another argument, so a function that pushes only its text argument to a vector releases a lock that it also takes.

A parameter with a function type links two arguments only when its own type mentions them. So `(fn (i64) i64)` links nothing.

What `(fn (a) b)` lets a `b` hold depends on the function that the call passes. The compiler follows the borrow through the body of a closure, and through the signature of a named function or a template.

So `(map-some (some (peek (lock-it c))) (fn (g) (println (held g)) "s"))` releases the lock, and `(fn (g) (pair g "s"))` keeps it only for the first part of the pair.

A closure that stores its parameter in a name outside it, or returns it early through `try`, keeps the temporary too.

A closure holds what it captures. So `(run-it ((fn (g) (fn () g)) (peek (lock-it c))))`, where `run-it` calls its argument, keeps the lock while the result is in use, and `(fn () (println (held g)) 1)` in the place of the inner closure releases it when the call ends.

This holds when a block, a loop, a `match` or a closure called in place gives out the closure, and when the closure is called directly. A closure that stores a captured borrow in a name outside it keeps the temporary while that name is in use.

When the called or passed function is the value of an `if`, a `match`, a block, a loop or a closure called in place, the compiler asks each function that it can be, and one that ties the argument is enough to keep the temporary.

A call of a trait method follows the signature that the trait emits, whether the call names an implementing type or goes through a bound.

So the result of `(fn ((ref self) (ref guard)) (ref str))` borrows only from `self`, and a loop that starts with such a call releases the lock that it passes.

A part whose type is a type parameter lends nothing to a part whose type writes its own borrow. So reading `:text` of a `(defstruct (note a) :item a :text (ref str))` releases a lock that `:item` holds.

A function that a local name holds, or that a call, a field or a pattern gives, has no signature that the compiler reads. The one exception is a call that gives back a function that it takes, such as `(give-back pick)`. So a call of any other such function, or a call that passes it, lends every argument.

A loop that starts with such a call, and takes the same lock in its body, waits forever. To release the lock first, write the closure in the call, or name the function with `defn`.

A template whose result is an iterator lends the result only the arguments whose lifetimes its written type names there.

A function whose result is an iterator or a closure lends every argument, because Rust lets such a result capture every lifetime.

A `rust` template's written type must name every borrow its result keeps. The compiler trusts it to decide how long the template's arguments live, and a type that leaves out a borrow the Rust text keeps is a rustc error in your template.

## The `owner` binding

When a name, or a temporary that a call or a template binds, holds a borrow of a temporary that Rust would drop at the end of the statement, the temporary goes into an `owner` binding.

By default the `let` first declares `owner` and the value is assigned to it where it is written, as `{ owner = value; &owner }`, so every form runs where and as often as it is written: a value in a branch of an `if` or a `match`, the last form of a block or an argument of a template runs only when its code does.

The value binds before the `let` instead, as `let owner = value;`, when two conditions hold on the way from the `let` to the value.

Every operand written ahead of the value is a literal, so a local, a global or a closure ahead keeps the first form.

Every callee on the way is a `defn` name, or a `rust` template with no block, closure, branch, loop or `;` that uses each placeholder once and runs nothing before the lent placeholder but placeholders of literals.

So `(let (letter (first-letter (as-str (str name "-a")))) ...)` emits `let owner = format!("{}-a", name); let letter = first_letter(owner.as_str());`, and `(keep n (as-str (announced "x")))` with a local `n` assigns the value in place.

A borrow of a field of such a value is a borrow of the value, through any number of written `ref`s, so `(:title (ref (ref (make-page name))))` binds `let owner = make_page(name);`.

A borrow of a borrow binds the inner borrow, because the emitted Rust gives both borrows one lifetime: `(label-of (ref (ref page)))` emits `let owner = &page; label_of(&owner)`, and where the value is assigned in place, each borrow gets its own owner.

When a `local`, or a temporary that a call or a template binds, holds a block whose value holds a borrow, the owner of each `local` written directly in the block is declared before that binding and assigned inside the block, as `owner = value;` where the short form would bind it, so a borrow that the block returns outlives the block.

A `local` of the block that the block's value borrows, through a `ref`, a field read, a borrowed argument or another `local` of the block, is declared before that binding as well, with its `mut` and its written type, and assigned where it is written: `(do (local page (make-page name)) (title-of (ref page)))` emits `let page; let shown = { page = make_page(name); title_of(&page) };`.

A block of one `local` that returns it is that `local`'s value.

A `local` in any other block whose value holds a borrow, or in a `match` arm, is on the way to that value.

Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

A template that binds its arguments and whose result holds a borrow keeps each argument value that the result can borrow the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

A temporary that Rust promotes to a constant, such as `(->point :x 1 :y 2)`, lives for the whole program, so in every form but `let` and `local` it stays in place.

So does an item that a written `ref` reads by index, because the emitted `&cells[0]` already borrows from the vector: `(again (do (ref (at (:cells r) 0))) 1)` emits `again({ &r.cells[0] }, 1)`. A vector that is itself a temporary still gets an `owner`.

A borrow that stays within a block keeps its `owner` in that block, also when an `if`, a `match`, a loop or another block gives it to the block's name. So the temporary ends with the block, before the rest of the statement runs.

When an `if`, a `match`, a block or a closure called where it is written gives out a borrow of a temporary inside it, the `owner` is declared before the whole statement, so `(println (loop (p (as-str (str "zz"))) p))` declares `owner` before the `println!`.

When a call or a form ends the borrow of a temporary that does something when dropped, the `owner` is declared in a block around that call or form: `(let (a (pick (if yes (peek (lock-it c)) (peek (lock-it d))) "s")) ...)` emits `let a = { let owner; let owner_2; pick(if yes { ... } else { ... }, "s") };`, so both locks are free in the body.

That holds wherever the emitted Rust puts the argument in a statement of its own: a template that binds its argument or uses it twice, a call that evaluates an argument before its other arguments, a named call that reorders its arguments, a `recur`, an `assoc` and an `update`.

An `owner` goes before the whole form only when the result or a store carries the borrow on.

A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

No `owner` is lifted out of an argument that a template runs inside a closure or a loop. A borrow that ends inside such an argument gets its `owner` there, in a block around the call that ends it.

A closure starts at a `|` that begins an expression, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

Its help binds the value with `let` before the call, which builds the value once, before the template runs.
