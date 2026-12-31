# Names that a borrow leaves a `match` arm with

A name that a `match` arm binds, and whose value a borrow leaves the arm with, is declared before the statement that uses the borrow, whether or not that statement binds a name.

  The arm assigns it where the pattern binds it, so `(println (match (str "tt") (y (as-str y))))` emits `let y; println!("{}", { y = "tt".to_string(); y.as_str() });`.

  When the pattern binds the name inside a case or a struct, the pattern binds `y_2` and the arm starts with `y = y_2;`.

  A statement that declares such a name and has forms after it goes into its own block, so the value drops at the end of the statement and not at the end of the function.

  The block holds only such names.

  An `owner` that the statement needs is declared before the block, as `let owner; { let v; out.push(...); }`, so it still drops at the end of the enclosing body.

  When the value of such an `owner` binds before the statement, each name that the value assigns is declared before that `owner`, outside the block.

  A loop declares the name at the start of each turn.

  A `match` whose value nothing uses declares no name further out, and neither does a `match` or a block in one of its arms whose value goes only into that value.

  When the pattern is one name and the matched value may lend a temporary, as in `(match (pair (ref (vec 1)) (str "a")) (w ...))`, the name stays in its arm, where an `owner` or its `let` keeps the temporary.

  A part of the matched value whose type holds a borrow may lend one unless it is a name, a literal, a case, a struct or a pair of such parts, or a `ref` of a local, of its field, of a literal or of a `def` that emits no template.

  A call therefore keeps the name in its arm, even `(vec "a")`, and so does a `def` that emits as its template, because the text of a template can borrow what it builds, as `&[{0}, {1}]` does.

  In an `if`, a block or a `match` inside the matched value, the rule reads the value of each branch.

  A name whose value may run a destructor stays in its arm, so the destructor still runs at the end of the arm.

  A pattern on a reference binds references, so no name inside it is declared further out.
