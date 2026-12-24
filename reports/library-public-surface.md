# One place that defines what a library makes public

Research for item rm-0d06, on `main` at `6caac91dc` (Knave 0.24.0). Nothing in this report is built. Text marked "proposed" does not exist in the compiler.

## Answer

Add one form, `public`, that only the library root may hold:

```lisp
(public badge-text label make-badge shout)
```

- Another project can import the names in the root's `public`, and nothing else.
- `export` keeps one meaning in every file: the other files of the same project can import the name.
- A name in `public` is also exported, so nobody writes a name twice.
- No other module of a library can be imported from outside. `(use tags/labels label)` becomes an error.
- `public` in any other file is an error.

This is the `(lib-export ...)` of the item under a shorter name. The runner-up is plain `export` in the root. It needs no new form and changes fewer files, but then only the name of the file says whether an `export` is public. You named that as your doubt. `AGENTS.md` also puts the user's experience before "few rules", so the explicit form wins.

## What happens today

I ran each of these with the compiler of this commit.

| Case | Result today |
| --- | --- |
| `(use tags/labels ...)` from another project | Works. Every export of every file is public |
| A public macro that expands to a private name of its module | Works. The name resolves where the macro was written |
| A public function that returns a struct the library does not export | Works. The consumer can pass the value on, but writing its type is `L0201`, "cannot find type `badge`" |
| A name the root does not export | `L0205`, whose help says to add it to the library's `export`, in a file the consumer often cannot edit |
| A library macro whose template holds `(use tags/labels (unquote name))` | Works in the consumer's file |
| `knave build` of a library | Each export of each file is `pub`, but each module is a private `mod`, and the root has no `pub use` |
| `knave doc --write` of a library | One page per file. The root's page only links to the names it re-exports |

The `knave build` row is a defect of its own. The root of `knave-commandant` only re-exports, so the crate that `knave build` writes for it has no public item at its root. A Rust program can reach none of its 65 public names.

Three libraries are in use: `knave-commandant`, `ledelint` and `kogworks`, which lists itself. Every import of them in Kogworks and rmap names the root.

## The example library

Each alternative below writes the same library, `tags`. Its public names are `badge-text`, `label`, `make-badge` and `shout`. Its two files share `bracket`, which must stay inside. The struct `badge` stays private to the root.

The first version is code that works today, and a second project used all four names. The others are proposed syntax, except that version 5 is also valid today.

### 1. Plain `export` in the root

The root's exports are public. An `export` in any other file reaches only the project.

```lisp
;; project.knv
(defproject tags)
;; src/lib.knv
(use labels bracket label)

(export badge-text label make-badge shout)

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
;; src/labels.knv
(export bracket label)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
```

- **For:** no new form. `knave-commandant`, `ledelint` and `kogworks` change nothing. The lint `exported-for-tests` already works this way.
- **For:** the rule fits in one sentence about `use`: another project can load only the root.
- **Against:** a reader of `labels.knv` sees `export` and cannot tell that it is not public. A reader of `lib.knv` cannot tell that it is.
- **Against:** the root cannot share a name with the project alone. If `src/main.knv` imports a helper from `lib`, that helper is public.
- **Wrong file:** no error is possible. An `export` in `labels.knv` that the author meant as public compiles, and the consumer finds out.

### 2. A form of its own in the root (recommended)

```lisp
;; project.knv
(defproject tags)
;; src/lib.knv
(use labels bracket label)

(public badge-text label make-badge shout)

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
;; src/labels.knv
(export bracket label)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
```

- **For:** the word says what it does, in the one file where it may appear. A search for `(public` finds a library's whole surface.
- **For:** `export` means the same in every file, the root included, so the root can also share a name with the project alone.
- **For:** the compiler can refuse it in the wrong file.
- **Against:** one more form to learn, and one more kernel form. The prelude cannot express it, because the compiler has to apply it when another project's `use` resolves.
- **Against:** every library root changes one word, in this repository too. The counts are below.
- **Wrong file:** an error at the form, shown below.

`(lib-export badge-text label make-badge shout)` works the same way. I prefer `public` because `lib-export` still reads as a kind of `export`, and `public` answers the reader's question in one plain word. A search found no use of the name `public` in the prelude, Kogworks or rmap.

### 3. A list of names in `project.knv`

```lisp
;; project.knv
(defproject tags
  (exports badge-text label make-badge shout))
;; src/lib.knv
(use labels bracket label)

(export badge-text label make-badge shout)

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
;; src/labels.knv
(export bracket label)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
```

- **For:** it matches `exported-tasks`, which already lists a library's public tasks there.
- **Against:** each public name is written in two files, and the two lists can disagree, which needs its own error.
- **Against:** a rename in the code needs an edit in the project file, far from the definition.
- **Wrong file:** the section exists only in `project.knv`, so the question does not arise.

### 4. A list of modules in `project.knv`

```lisp
;; project.knv
(defproject tags
  (public-modules lib))
;; src/lib.knv
(use labels bracket label)

(export badge-text label make-badge shout)

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
;; src/labels.knv
(export bracket label)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
```

- **For:** the list is short, and it offers whole modules, as Haskell and Elm do.
- **Against:** two places decide. The list opens a module, and that module's `export` then decides the names.
- **Against:** listing `labels` would publish `bracket` too, so a module cannot hold a public name beside a shared one.
- **Wrong file:** as in alternative 3.

### 5. A folder of private modules

```lisp
;; project.knv
(defproject tags)
;; src/lib.knv
(use internal/labels bracket label)

(export badge-text label make-badge shout)

(defstruct badge
  :text string)

(defn make-badge (text)
  (->badge (bracket text)))

(defn badge-text ((b badge))
  (clone (:text b)))

(defmacro shout (text)
  (template (println (bracket (unquote text)))))
;; src/internal/labels.knv
(export bracket label)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
```

- **For:** the path says that a module is private. The prelude does this with `prelude/internal/`. Deep paths keep working for every other module.
- **Against:** a file is public until its author moves it, which is the state you want to end. All 79 other modules of `knave-commandant` would have to move.
- **Against:** no single place lists what is public, and one folder name gets a special meaning.
- **Wrong file:** no error is possible. A helper left outside the folder is public.

### Comparison

| | Reader sees what is public | A new file is public | New rules to learn | A mistake is reported | One place |
| --- | --- | --- | --- | --- | --- |
| 1. Plain `export` in the root | Only by knowing the file's role | No | One, for `use` | No | Yes |
| 2. `public` in the root | Yes | No | The same, and one form | Yes | Yes |
| 3. Names in `project.knv` | Yes, in another file | No | The same, and one section | Yes, when the lists disagree | Yes, but written twice |
| 4. Modules in `project.knv` | In two steps | No | The same, and one section | No | No |
| 5. `internal` folder | From the path | Yes | One folder name | No | No |

I also looked at a marker in each file, such as `(export label :public)`. It spreads the answer over every file, so it fails the main request.

## Other languages

| Language | What marks the public part | Can a consumer import a deeper module? | A public function uses a private type | A public macro uses a private name |
| --- | --- | --- | --- | --- |
| Rust | `pub`, and [a `pub use` can expose an item of a private module](https://doc.rust-lang.org/reference/visibility-and-privacy.html#re-exporting-and-visibility) | [Only through public ancestors](https://doc.rust-lang.org/reference/visibility-and-privacy.html) | [A warning, `private_interfaces`](https://doc.rust-lang.org/rustc/lints/listing/warn-by-default.html#private-interfaces) | [Refused for `macro_rules!`: `$crate` has no effect on visibility](https://doc.rust-lang.org/reference/macros-by-example.html#hygiene) |
| Go | [A capital first letter](https://go.dev/ref/spec#Exported_identifiers) | [Yes, except below `internal`](https://pkg.go.dev/cmd/go#hdr-Internal_packages) | [Allowed. The linter revive warns](https://github.com/mgechev/revive/blob/master/RULES_DESCRIPTIONS.md#unexported-return) | No macros |
| Haskell | [An export list per module](https://www.haskell.org/onlinereport/haskell2010/haskellch5.html), and [`exposed-modules` in the package file](https://cabal.readthedocs.io/en/stable/cabal-package-description-file.html#pkg-field-library-exposed-modules) | [Only an exposed module. `other-modules` are hidden](https://cabal.readthedocs.io/en/stable/cabal-package-description-file.html#pkg-field-other-modules) | [Allowed. The consumer cannot write the type](https://www.haskell.org/onlinereport/haskell2010/haskellch5.html) | Not checked |
| Elm | [`exposing` per module](https://guide.elm-lang.org/webapps/modules.html), and [`exposed-modules` in `elm.json`](https://github.com/elm/compiler/blob/master/docs/elm.json/package.md) | [Only an exposed module](https://github.com/elm/compiler/blob/master/docs/elm.json/package.md) | [Allowed. An `elm-review` rule reports it](https://github.com/jfmengels/elm-review-common/blob/master/src/NoMissingTypeExpose.elm) | No macros |
| Node | [`exports` in `package.json`](https://nodejs.org/api/packages.html#main-entry-point-export) | [Only a listed subpath. Any other is `ERR_PACKAGE_PATH_NOT_EXPORTED`](https://nodejs.org/api/packages.html#main-entry-point-export) | No static types | No macros |
| Gleam | `pub` per definition. [`internal_modules` in `gleam.toml` hides modules from the docs](https://github.com/gleam-lang/gleam/blob/v1.0.0/CHANGELOG.md) | [The setting, whose default is `internal` folders, covers only the documentation](https://github.com/gleam-lang/gleam/blob/main/compiler-core/src/config.rs) | [An error, "Private type used in public interface"](https://github.com/gleam-lang/gleam/blob/main/compiler-core/src/error.rs) | No macros |
| Racket | [`provide` per module](https://docs.racket-lang.org/guide/module-provide.html) | [Yes, a path can name any file of a collection](https://docs.racket-lang.org/reference/require.html) | No static types | [Allowed. A macro can expand to an unexported name](https://docs.racket-lang.org/guide/stx-certs.html) |
| Clojure | [Public unless `:private`, which states intent: private vars stay globally accessible](https://clojure.org/reference/vars) | [Yes. Libs have naming conventions only](https://clojure.org/reference/libs) | No static types | [Refused by the compiler: "is not public"](https://github.com/clojure/clojure/blob/master/src/jvm/clojure/lang/Compiler.java) |

Two more have a rule worth knowing. OCaml's Dune takes [a `private_modules` list](https://dune.readthedocs.io/en/stable/reference/dune/library.html). Dart has [a `lib/src` folder that other packages should never import from](https://dart.dev/tools/pub/package-layout).

Three points follow.

- A Rust crate can list its public names in its root with `pub use`, a spelling that differs from a plain import. `public` is the same idea, and it is the only way.
- Haskell, Elm and Node decide in the package file, by module. Another list then decides the names.
- For macros, Knave already does what Racket does. Rust and Clojure make the author publish the helper.

## The questions

### Can a library offer a whole module?

Not in the first build. The root re-exports `get` from `http/client`, and a consumer writes `(use http get)`.

If it is wanted later, the root can say so in the same form, and no existing library breaks:

```lisp
(public ok? (module http/client))
```

A consumer then writes `(use http/client get)`. The marker `module` is needed because `client` alone could be a name, and `shape/circle` already names an enum case.

I recommend waiting. With it, the `export` list of `client.knv` decides what is public, so there are two places again. No library in use needs it. The cost of waiting is that two modules that both define `get` need two different names, because `export` cannot rename.

### A public function with a type that is not public

Allow it, and warn the library's author.

It has a real use. An exported struct has all its fields public, so a struct that is not public is the way to give out a value whose fields stay hidden, as `badge` does above. An error would remove that.

But the consumer cannot write a signature for such a value, and in rm-4eb4 you decided that a user must be able to write any signature the compiler infers. So a new lint, on at `warn`, labels the public name (proposed):

```text
warning[L08xx]: `make-badge` is public, but its type `badge` is not
 --> src/lib.knv:3:26
  |
3 | (public badge-text label make-badge shout)
  |                          ^^^^^^^^^^ returns `badge`
  |
  = help: add `badge` to `public`, so that other projects can write its type
```

`knave-commandant` would get 3 warnings. Its public types `matches`, `spec-error` and `stop-reason` hold 5 types that its root does not export: `arg-match`, `option-match`, `order-error`, `completion` and `version`. I found no public function whose own signature names a private type.

A Rust consumer needs more. A `pub` function whose type is `pub(crate)` compiles in the library with a warning, but a call from another crate fails with "type `Hidden` is private". So the emitted type has to be `pub`, with its fields `pub(crate)`.

### A public macro that expands to a private name

It keeps working, with no new rule. The check applies only to a name that a `use` lists. `shout` expands to `bracket`, which resolves in the module that wrote the macro. I ran this case from a second project.

One case needs care: a library macro whose template writes a `use` of a private module of that library. It works today. Judge the path by the module that wrote it, not by the file it expands into. That matches the rule you accepted for private fields in rm-6a47. Today's check of `prelude/internal/` uses the file it expands into, so the build has to change that.

### What `knave build` marks `pub`

- Each public item is `pub`, and the crate root has a `pub use` for each one that another module defines. I checked this shape with rustc: `pub use crate::labels::label;` makes `label` callable from another crate while `mod labels` stays private.
- A type in a public signature is `pub`, for the reason above.
- An item that is only exported is `pub(crate)`, unless the project's own program links the crate and names it (see rm-311a below).
- A macro has no Rust item, so it is not in the crate.

```rust
// proposed lib.rs of `tags`, bodies left out
pub use crate::labels::label;
pub struct Badge { pub(crate) text: String }
pub fn make_badge(..) -> Badge { .. }
pub fn badge_text(b: Badge) -> String { .. }
mod labels {
    pub(crate) fn bracket(..) -> String { .. }
    pub fn label(..) -> String { .. }
}
```

### What `knave doc --write` lists

In a project with a library root, write one page: the root's, with a full section for each public name, wherever it is defined. Today the pages of `tags` document `bracket` like any other function, and the root's page has `label` only as a link.

A project without a library root keeps one page per file. `knave doc <term>` in a terminal still answers for any name.

### How much changes

| Files | 1. Plain `export` | 2. `public` |
| --- | --- | --- |
| Fixture programs that import a deep path: `app`, `rootless-app`, `hidden-file` | 3 | 3 |
| Fixture library roots that hold an `export` | 0 | 18, of which another project lists 12 |
| Tests in `tests/cli.rs` that write a library root and an `export` | 0 | up to 29 |
| Explanation pages whose example has a library root with an `export` | 0 | 19 |
| Explanation pages with new text | `L0205`, `L0255` | `L0205`, `L0255` and one new code |
| `examples/` | 0 | 0: no example is a library |
| `docs/language.md` | Projects, Modules, `doc --write`, `L0812` | The same, and the table of kernel forms |
| `docs/reference/` | 0 | 0: no page covers modules |
| `skills/writing-knave/SKILL.md` | 1 rule | 1 rule and 1 table row |
| Prelude | The `prelude/lint.knv` docstring | The same, and a header shape for the formatter |

Two more fixtures write a deep path, `rootless-missing-module` and `hidden-directory-module`. Neither path names a file of the library, so both keep `L0204`. The counts come from text searches, not from a prototype.

## The diagnostics (proposed)

**A `use` of a private module is `L0255`.** That code already reports a `use` of `prelude/internal/`, so one code covers both. With this program:

```lisp
;; project.knv
(defproject app (libraries (tags :path "../tags")))
;; src/main.knv
(use tags/labels label)

(defn main () (println (label "a")))
```

```text
error[L0255]: module `tags/labels` is private to library `tags`
 --> src/main.knv:1:6
  |
1 | (use tags/labels label)
  |      ^^^^^^^^^^^ only `tags` can import this module
  |
  = help: `tags` makes `label` public: write `(use tags label)`
  = note: run `knave doc L0255` for an explanation
```

- This help appears when the root makes every listed name public. Otherwise the help lists the public names of the library.
- A path that names no file stays `L0204`, as for `prelude/internal/`.
- The names of a refused `use` are already bound as failed imports, so no second error follows.

**A name that the root does not make public stays `L0205`**, with other words for a library:

```text
error[L0205]: library `tags` does not make `bracket` public
 --> src/main.knv:1:11
  |
1 | (use tags bracket)
  |           ^^^^^^^ not public
```

It does not tell the consumer to edit the library, which they often cannot do.

**`public` outside the root is a new code.** `L0265` is the next free one. A search of the docs, the RFCs and the expander on every remote branch found no use of it.

```text
error[L0265]: `public` belongs in the library root
 --> src/labels.knv:1:1
  |
1 | (public bracket label)
  | ^^^^^^^^^^^^^^^^^^^^^^ `src/labels.knv` is not the library root
  |
  = help: write `export` to share these names with the project's other files, and `public` in `src/lib.knv` to offer them to other projects
```

## The rule on `knave-commandant`

It has 80 modules. Its root lists 65 names, and its other modules export 315. Any project can import those 315 today.

One file changes, by one word:

```diff
 ;; src/lib.knv
-(export ->arg-spec ->command-spec ->early-exit ->env
+(public ->arg-spec ->command-spec ->early-exit ->env
```

- The 79 other modules, the three programs under `examples/`, the README, Kogworks and rmap need no change for the rule.
- `project.knv` and the files that `knave upgrade` writes change only because the library moves to the new Knave version.
- To clear the 3 warnings above, the root adds `arg-match`, `option-match`, `order-error`, `completion` and `version`, or the author turns the lint off.
- `ledelint` and `kogworks` change the same word in their own `src/lib.knv`.

Under alternative 1, no file of the three changes.

## How it fits the other designs

**rm-7f1d, library module identity.** The two fit, and this rule makes that one smaller. That design reports a clash when a program module and a library share a name. Once a library offers only its root, `(use hints/labels label)` in a program can only mean the program's own `src/hints/labels.knv`. So only the bare name `hints` can be ambiguous, and `lib/hints/labels` is never a valid fix. When the program has no such file and the library does, the error is `L0255`. A library's module keeps `hints/labels` as its path in messages.

**rm-0cac, `(use module)`.** `(use tags)` then `(tags/label "a")` reaches exactly the names in `public`. For a library, the question of a nested module's prefix goes away, because no nested module can be imported. It stays for the project's own modules. If whole modules are added later, `tags/label` could be a name or a module, so the RFC of rm-0cac should come before that.

**rm-311a, the program that links its library.** The program belongs to the project, so it may import any export and not only public names. Rule 7 of the draft RFC makes "each export" `pub`. It should say "each public name, and each item that the program crate names". Rust's `pub` is then wider than Knave's `public` in such a crate, and the root's `pub use` lines show a Rust reader what is meant for them. The RFC also needs the `pub` types above. Its error for an exported function whose field type stays open, from rm-7982, can stay on every export, because the program can call each one.

## Decisions for the owner

1. **Where is the public part defined?** (a) A form of its own in the root, recommended. (b) Plain `export` in the root. (c) Names in `project.knv`. (d) Modules in `project.knv`. (e) A private folder.
2. **If (a), what is it called?** (a) `public`, recommended. (b) `lib-export`. (c) Another name.
3. **Can a library offer a whole module?** (a) Not now, recommended. (b) Yes, with `(module http/client)` in the form.
4. **What about a public name whose type is not public?** (a) Allowed, with a lint at `warn`, recommended. (b) An error. (c) Allowed in silence.
5. **What does `knave doc --write` write for a library?** (a) One page of public names, recommended. (b) One page per file, as today, with the root's page in full.

Options (a), (b) and (c) of decision 1 end the promise of deep paths in `docs/language.md`. Option (d) keeps it for a listed module, and (e) for a module outside the folder.

## Items that follow, in order

1. **Design:** an RFC for the answers above. It amends RFC 0061 on the `use` of a library and RFC 0085 on what a library crate marks `pub`. It also settles what `module-exports` returns for another project's library. I suggest the public names.
2. **Build:** the `public` form, `L0265`, its header shape, and the change of `export` to `public` in the library roots of this repository. Nothing is refused for a consumer yet.
3. **Build:** the check at `use`: `L0255` for a private module, the new words of `L0205`, and the rule that the module that wrote a path decides. Kogworks, `ledelint` and `knave-commandant` change their roots when they move to this release.
4. **Build:** the lint `exported-for-tests` of rm-15f2 reads `public` in place of the root's exports, as shown below. It can land beside item 3.
5. **Build:** `knave build` marks `pub` by `public` and writes the `pub use` lines. It should come before rm-28e4, the build of rm-311a.
6. **Build:** `knave doc --write` for a library.
7. **Build:** the lint for a public name whose type is not public.

The RFC of rm-7f1d can be written before or after item 1, but it should state the smaller clash rule. Under alternative 1, items 2 and 4 fall away.

### The change to `exported-for-tests`

The lint counts every export of the root as used. With `public`, only the names in `public` count. This root is judged differently:

```lisp
;; src/lib.knv
(public label)
(export bracket)

(defn bracket (text) (str "[" text "]"))

(defn label (text)
  (str "label " (bracket text)))
;; tests/unit/label-tests.knv
(use lib bracket)

(deftest brackets-text
  (assert (= (bracket "a") "[a]")))
```

Today, with `(export bracket label)`, the lint is silent about `bracket`, because the root exports it. After the change it warns: outside its module only a test reads `bracket`, and no other project can. `label` stays silent.

## What was not checked

- No prototype was built, so the effect on speed and the exact number of changed snapshots are unknown.
- The Haskell cell for macros was not researched.
- The types of `knave-commandant` were read from the Rust that `knave build` wrote for its commit `28751e0`. A text search matched 43 Rust items to the 65 names. I did not check the others one by one, so the 3 warnings are a lower bound.
