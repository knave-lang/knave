# Borrows of temporaries

- A borrow of a value that a call or a constructor builds lives as long as the binding that holds it, except where the rule for a name that is never mentioned ends it sooner.

  When a `local`, or a temporary that a call or a template binds, holds a borrow of such a value, and Rust would drop the value at the end of the statement, the value goes into an `owner` binding.

  A temporary has an effect when its drop can run code that the program can see, such as a `destructor` or the drop of a program's own `deftype`. A closure, a trait object, an iterator, a type parameter that is not `copy` and a prelude type whose `deftype` does not write `(drop none)` count too.

  If a definition never mentions the name of a `let` or a `local`, the statement goes into its own Rust block, so each `owner` drops before the body runs. `(let (p (pair (peek (lock-it c)) 1)) (println (free? c)))` emits `{ let owner = ...; let p = (peek(&owner), 1); }` ahead of the `println!`.

  The statement gets the block only when each of these conditions holds:

  - One of the temporaries that the statement keeps has an effect, and the drop of the name's own type has none.
  - The way from the statement to each `owner` passes only through calls, structs, cases, fields, written `ref`s, `try` and the branches of an `if`.
  - Each callee on the way is a definition, a trait method or a `rust` template, and not a local.
  - No `rust` template that the program writes is a callee on the way while its text, a type clause or its `lent` clause mentions a local of the definition. A local is each binding of the definition, such as a parameter, a name in a pattern or a name of an inner function, in scope or not.
  - No temporary holds a borrow, and no other argument or part on the way can store one.
  - Each field read and each written `ref` on the way is inside an argument of a call.
  - The value binds no name at any depth, neither in a pattern of a `match`, a `let` or a `local` nor as a parameter of a function. The emitted Rust can declare such a name ahead of the statement, and the block would drop its value.
  - No Rust text of the definition mentions the unused name or `owner`.

  An argument or a part can store the borrow when it is passed as `mut`, or when its type holds a reference, a function, a trait object or a Rust type. A Rust type that states `(drop none)` counts only when its text names a reference or a lifetime other than `'static`.

  A template that mentions a local can store the borrow in it, as `(rust "{{ refs.push({0}); {0} }}" ...)` stores it in `refs`.

  A temporary holds a borrow when its type holds a reference, a function, a trait object, an iterator or a Rust type whose text names a reference or a lifetime other than `'static`.

  A Rust type that borrows from the program writes that lifetime in its text, as in `(deftype view (rust "std::slice::Iter<'_, i64>"))`. If the text leaves the lifetime out, rustc can refuse a program in which a template stores a borrow of the temporary.

  Rust text mentions a name when it holds the emitted name as a word, as `(rust "**xyz" i64)` mentions `xyz`. The word counts with or without the `r#` of a keyword and the number that shadowing adds, so `xyz_2` mentions each `xyz` of the definition.

  Rust text that the compiler cannot read whole mentions every name, `owner` included. The compiler reads a text whole only when each of these conditions holds:

  - The text is one Rust expression that the compiler can read, as `L0247` lists them, or one block from its first `{{` to its last `}}`. A further statement or item, as in `(rust "f({0}); let extra = 5" ...)`, leaves a binding behind.
  - Each macro that it calls is `print!`, `println!`, `eprint!`, `eprintln!`, `format!`, `vec!`, `write!` or `writeln!` of the standard library, because another one, such as `include!`, can write any name.
  - It holds no `macro_rules!`, no `extern` and no attribute. Each `use` in it imports from `std`, `core` or `alloc` and renames nothing except to `_`.
  - No placeholder touches a letter, a digit, `_`, `r#`, a backslash or another placeholder, because `**{0}een` can spell `seen`.
  - It holds no character outside ASCII, no `\u` or `\x` escape and no backslash at the end of a line.

  Rust text is each text of a `rust` template that the program writes in the definition, or that a `def` of the program names and the definition uses. The texts of a template are the template itself, each type clause and the `lent` clause.

  A template that a macro of the program writes counts, and so does a template of a program's own module under a `prelude/` directory. The templates of the prelude do not count, and a string literal is no Rust text.

  In every other case the temporaries live until the body ends. So `(let (x (push-view! v (peek (lock-it c)))) ...)` keeps the lock, and so does `(let (x (ref (lock-it c))) ...)`.

  A name of the pattern of a `let-match`, or of a `match` whose only arm always matches, keeps such a value in the same way, under the conditions of [matched-temporaries.md](matched-temporaries.md).

  By default the `let` first declares `owner` and the value is assigned to it where it is written, as `{ owner = value; &owner }`, so every form runs where and as often as it is written: a value in a branch of an `if` or a `match`, the last form of a block or an argument of a template runs only when its code does.

  Where that block starts a statement, a `match` arm or the last form of a block and an index follows it, it stands in parentheses, as `({ owner = value; &owner })[0]`, because Rust would end the statement at its `}`.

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

  A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement, as `docs/language/match-names.md` says.

  Only the first form of a block binds before the `let`, because a later form can read the block's earlier locals, so the value of a named call that reorders its arguments, such as `(cut :size 2 :text (as-str (:title (make-page "ab"))))`, binds before the `let` that holds the call, and a value after another local of the block is assigned in place.

  A template that binds its arguments and whose result holds a borrow keeps each such argument value the same way, in an `owner` declared before the statement that holds the call, whether or not that statement binds a name, so `(println (longer (as-str (announced "aa")) (as-str (announced "b"))))` declares `owner` and `owner_2` before the `println!`.

  A template inside a closure, a block or a `match` arm keeps its values in that body's statement.

  A borrow that Rust extends to the binding, such as `(let (text (ref (str name "-d"))) ...)`, a `ref` in a struct field or a case payload, or `(let (title (:title (make-page))) ...)`, stays in place.

  A template that runs an argument inside a closure or a loop builds the argument's temporaries there, where no `owner` can keep them, so when the template's result holds a borrow and the template's signature ties that argument's parameter to the result, an argument that lends a temporary is an error, `L0521`, from the ownership stage.

  An argument whose parameter the result does not borrow, as `{1}` in `{0}.iter().find(|s| s.len() == {1}.len())` with a result that borrows only `{0}`, may lend a temporary, and the temporary lives until the closure returns.

  No `owner` is lifted out of an argument that a template runs inside a closure or a loop.

  A closure starts at a `|` that begins an expression, and a loop body is the block after `loop`, `while` or `for`, with a `while` condition counted as part of its loop.

  Its help binds the value with `let` before the call, which builds the value once, before the template runs.
