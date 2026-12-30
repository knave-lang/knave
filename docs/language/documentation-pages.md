# Documentation pages

## Pages that `knave doc --write` writes

**`prelude/documentation` writes a module's page as Markdown.**

`(documentation-page path written-modules prelude-modules types)` expands to the page of the module at `path` as a string, and `(documentation-names path)` to the names it exports, one per line.

A page opens with `# path`, then the module docstring.

Each exported name that the module defines gets a section: an anchor `<a id="name"></a>` with the raw name, a `## ` heading, a fenced block that holds the name's header and, when `types` holds a `(name "type line")` entry for it, a blank line and the type line, as `knave fmt` separates two top-level forms ([RFC 0076](../../rfcs/0076-doc-header-layout.md)), then the docstring.

A name the module only re-exports, from a module in either list, goes to a closing `## Re-exported names` list that links each name to its home page instead.

A kernel form that the prelude does not re-export, such as `struct`, has no section on the page of `prelude`. `knave doc <name>` prints its page (see [Docstrings](docstrings.md)).

The header block and a paragraph of docstring examples get a `knave` fence.

A fenced block that the docstring writes stays as written, except that an opening fence with no language gets `knave`.

Before it writes a page, `knave doc --write` lays out the code of each `knave` fence as `fmt` lays out docstring code (see [Source formatting](source-formatting.md)), with the shapes of the page's module.

The exception is that a fence keeps the written separation of its forms and adds no blank line: the header block keeps the blank line above its type line, a fenced example paragraph stays tight, and a fence from a docstring keeps the blank lines that `fmt` gave it ([RFC 0071](../../rfcs/0071-docstring-code-format.md)).

Code of a `knave` fence that does not read stays as written on the page, and the command warns `L0109` at its line of the page.

**A docstring links to a term with brackets, as Go does: `Returns an [option]'s value`.**

The name between the brackets resolves in the scope of the page's module, and links to the module that defines it, or else the first listed module that exports it.

A link to a term outside that scope writes the module path, `/` and the name in the brackets: `[geometry/area/size]`. The path is the full one that `use` writes, the module is one of either list, and the module must export the name.

The scope of the page comes first: when the whole text names a term there, such as the enum case `[shape/circle]`, the link goes to that term, and a term there that no listed module exports is no link.

When a path fits two modules, the longest module path wins: `[geometry/shape/circle]` is `circle` of `geometry/shape` when that module exports it, and `shape/circle` of `geometry` otherwise.

A path through a module that re-exports the name leads to the name's home page, and the link's text is what the brackets hold.

A qualified link is no import and no use of one, so `L0808` reports an import that only such a docstring named.

A name outside the page's scope is no link without its module path, even when a prelude module exports it.

A link between two pages of `written-modules` is relative, such as `../geometry/area.md#area`.

A link to a module of `prelude-modules` alone points at `https://knave-lang.org/docs/<module path>/`.

The fragment percent-encodes each character other than a letter, a digit, `-`, `.`, `_` and `~`, so a link to `>=` ends in `#%3E%3D`.

A name that resolves to no term that a listed module exports, a name with a space, a bracket followed by `(` or `[`, and brackets inside backticks or a fence stay as written.

`knave doc --write` prints no warning of such a name, because [only `knave lint` reports lints](lints.md#rules-and-levels). A program that expands `documentation-page` itself gets the lint `L0802` from `knave lint` at each name that resolves to no term that a listed module exports, labeled at the name in its docstring.

The help suggests only a spelling that links, from the first of these rules that finds one:

1. If a listed module exports the whole text between the brackets as a name, the help suggests the qualified link to that name.
2. If the text holds a `/`, the help suggests a close qualified link that keeps the module path or the name exactly as written.
3. The help suggests any close name, bare if the bare name links from the page and qualified otherwise.

No rule suggests a qualified link whose whole text names a term in the scope of the page that no listed module exports, because that text is no link. The rule then takes the next name or module path that links.

If no rule finds a spelling, the help suggests none.

A name that does not read back as one symbol, such as `[a(b]`, labels the whole docstring.

The command prints the warnings of the expansion that writes the pages, which loads every written module, and it still writes the pages.

`knave doc` prints the brackets as written.

**`knave doc --write [--output <dir>]` writes one page per module of the project, into `doc/` at the project root or into `<dir>`.**

It reads every `.knv` file under the source root as a module, whether or not the entry uses it, and leaves out the project's `tasks/` and `tests/` folders, hidden folders, the build folder, any folder that holds a project file, such as a library's folder, and any folder that leads out of the source root.

A file whose module path cannot be written is a usage error, one that takes a compiler module's path is `L0257`, and one whose module path starts with the name of a library the project lists is `L0258`, because the page would document the library instead.

It passes the written modules and the public prelude modules to `documentation-page`, one page per call, so each page has its own macro step budget.

The page of `geometry/area` goes to `doc/geometry/area.md`.

The type line of each name is the line that `knave doc --types --file <its own file>` prints for it: each module is checked on its own, so a call from a module that imports it does not narrow the type, and the command prints no warning of that check.

When a module's own check reports an error, such as a `(def nothing none)` that only a caller's use fixes, the command types that module from one check of the entry's program instead, as `knave check` checks it, and when that check fails, the command reports its errors, as `knave check` does.

A missing entry counts as an empty program, and an entry it cannot read for another reason is an error.

The other names of a module that falls back show the types its callers give them.

A module that neither its own check nor the entry's program can type is an error, even when the entry does not use it.

The command writes a marker file, `.knave-doc`, into the folder.

Before it writes, it empties a folder that holds the marker, so the page of a deleted module goes away.

It creates a missing folder and writes into an empty one.

A folder that holds files and no marker is a usage error that names the folder, and the command writes nothing.

A folder it cannot read or write is an environment error.

`--write` takes no term, and outside a project it is a usage error.

`knave doc --write --prelude` writes the pages of the public prelude modules instead, `prelude/internal/` left out, into `doc/` at the root of the nearest folder that holds a project file, which it does not read, or in the working directory when there is none.

The `prelude` page then holds full sections for the names `prelude` defines itself, and lists each name it re-exports with a link to its home page.

`knave doc --write --errors` writes the pages of the diagnostic codes instead, into the same folder as `--prelude`, and with `--prelude` it writes both sets.

They are `errors.md`, a table with one row per code that links each code to its page, and `errors/<code>.md` per explanation, which holds `# ` and the code's header, as in `L0501: use after move`, then the explanation.

A lint explained by a docstring counts as explained, and its page holds the docstring, so `errors/L0801.md` holds the docstring of `unused-binding`.

`knave doc --write --reference` writes the language reference into the same folder: `reference.md` from [`docs/reference/README.md`](../reference/README.md), and `reference/<page>.md` from each other page of `docs/reference/`, which the compiler embeds.

It combines with `--prelude` and `--errors`, and the three write into one folder.

## Header shapes

`(header-shape (form name ...))` states the header of a form's calls: the leading forms that belong with the form's name, before its body.

`(header-shape (defn name parameters))` says that the header of a `defn` call is its name and its parameter list.

`doc` shows the header of an undocumented definition (see [Docstrings](docstrings.md)), and `knave fmt` reads the same shapes to keep a header on a call's first line (see [Source formatting](source-formatting.md)).

A `:docstring` after the shape states that the form takes a docstring as the first form after its header, when another form follows it: `(header-shape (defn name parameters) :docstring)`.

A shape adds itself, such as `(defn name parameters)`, to its module's notes under `header-shapes`, and a `:docstring` adds the form's name under `docstring-forms`, so macro code reads both with `module-notes`.

A `:docstring-only` after the shape states that the form's only form after its header is its docstring, so the docstring ends the form: `(header-shape (document header) :docstring-only)`.

It also adds the form's name under `docstring-forms`.

A `:docstring` alone cannot state this, because the formatter does not expand: `(document twice "Doubles.")` and `(def greeting "hi")` read alike, and the `def` binds its string ([RFC 0071](../../rfcs/0071-docstring-code-format.md)).

A `:one-per-line` after the shape states that the formatter does not fill runs of atoms in a broken call, so each later form takes its own line apart from keyword pairs, as the prelude states for `enum`.

An `:arms` after the shape states that each list after the header, other than a keyword's value, is an arm, which stays on one line when it is at most as long as the fill width, whatever the number of lists inside it (see [Source formatting](source-formatting.md)): `(header-shape (match value) :arms)`, `(header-shape (cond) :arms)` and `(header-shape (defrule name) :docstring :arms)`.

A user macro with arms opts in the same way.

A `:bindings` after the shape states that the header's last form is a binding list, which alternates names and values and lays out one name and its value per line (see [Source formatting](source-formatting.md)), as `let`, `let-match`, `let-try` and `loop` do: `(header-shape (let bindings) :bindings)`.

A `:methods` after the shape states that each list after the header whose head is a name with no shape of its own and whose second form is a list is a method, which lays out like a `defn` when a body follows that list: the name and that list stay on the first line, the body indents 2 columns, and the method stays on one line only when its body is one form.

A method without a body, a trait's signature, lays out as a `type` declaration of the same signature does: `(cross (fn (point point point) float))` stays on one line as `(type cross (fn (point point point) float))` does, and a signature that does not moves to the next line, 2 columns in.

A blank line separates every two neighboring methods: `(header-shape (impl trait type) :methods)`, `(header-shape (trait name) :methods)` and `(header-shape (deftrait name) :docstring :methods)`.

The formatter does not expand, so it reads the `header-shape` forms themselves.

The prelude states the shapes of each of these:

- its seven definers and `def`, each with `:docstring`
- `document` and `module`, each with `:docstring-only`
- its macros whose calls have a header and a body, such as `(header-shape (loop bindings) :bindings)` and `(header-shape (when test))`
- the kernel forms whose header stays on the first line when the call breaks, such as `(header-shape (match value) :arms)` and `(header-shape (impl trait type) :methods)`

`prelude/prelude.knv` states the kernel's shapes, beside its re-export of the kernel.

`prelude/syntax` states `(header-shape (deftest name) :docstring)` and `(header-shape (deftask name parameters) :docstring)`, and `prelude/definers` states `(header-shape (defenum name) :docstring :one-per-line)`, `(header-shape (deftrait name) :docstring :methods)` and `(header-shape (deftype name) :docstring)`.

`prelude/project-file` states the shapes of `defproject` and its sections, and `fmt` reads it only for the project file.

The kernel's shapes include `(header-shape (if test))` and `(header-shape (do))`, so an `if` or a `do` that breaks indents its branches or forms 2 columns, and `prelude/macros.knv` states `(header-shape (fail message))` for the `code` module's `fail`.

A user macro states its own shape with `(use prelude/macros header-shape)`, below the macro's definition.

A shape that is not a list that starts with a name is `L0329`.

The name must refer to a binding where the shape is written, so a misspelled name is `L0201` with the closest name, and so is a shape above the definition of the macro it names, as a call above that definition is.

Any form after the shape other than `:docstring`, `:docstring-only`, `:one-per-line`, `:arms`, `:bindings` and `:methods`, each at most once, is `L0331`, and so is `:arms` beside `:methods`, because each states what every list after the header is.
