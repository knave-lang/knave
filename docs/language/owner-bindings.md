# Owner bindings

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
