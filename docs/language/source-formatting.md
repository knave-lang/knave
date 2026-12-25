# Source formatting

## Layout

`knave fmt [path]...` lays out each file in place, and each `.knv` file under a directory except in a hidden directory or the build directory: `target` at the project root, or at the walked directory outside a project, and prints nothing when it succeeds.

With no path in a project, from any directory in it, it lays out the project root's directory, the project file included, and `--check` prints each path relative to the working directory.

Outside a project, no path is a usage error.

`knave fmt --check <path>...` writes nothing, prints the path of each file that would change, and exits 1 if any would.

`knave fmt -` reads standard input and writes the laid-out text to standard output, and `--stdin-path <file>` names the file that the text comes from.

The command exits 0 when every file is laid out, 1 when a file does not read or would change under `--check`, and 2 for a usage error or a file it cannot read or write.

A project file that it cannot read is a warning that leaves the exit status as it is.

The layout has no options: 2 columns of indentation within an 80-column width.

The formatter owns every line break.

A list stays on one line when it fits in the width and either is at most 40 columns long, or is at most 60 columns long and holds at most two lists at any depth inside it, or is an arm of at most 60 columns, the fill width, whatever the number of lists inside it, except that a form whose header shape carries `:docstring`, a definer such as `defn`, stays on one line only when its body is one form.

A docstring counts as a body form, and a form with a docstring never stays on one line, so a documented definition always puts its docstring on its own line, and so do `(document header text)` and `(module text)`.

An arm is a list after the header, other than a keyword's value, of a form whose shape carries `:arms`, and each arm decides alone, so one long arm does not break a short one.

A list that breaks lays out by the head's header shape (see [Header shapes](documentation-pages.md#header-shapes)).

A shaped list keeps its header on its first line and indents each later form 2 columns.

A method of a form whose shape carries `:methods` keeps its name and the list after it on its first line when a body follows, a method without a body lays out as a `type` declaration of the same signature, and a blank line separates every two neighboring methods (see [Header shapes](documentation-pages.md#header-shapes)).

A `use` keeps its module path and first name on its first line, and an `export` keeps its first name there; both then fill each line with names up to the 60-column fill width, and each later line starts under the first name.

Any other call aligns its arguments under the first argument, or puts every argument on its own line 2 columns in when that takes fewer lines or the aligned layout does not fit, with two exceptions:

- An atom too long to fit, with the parentheses that close after it, even 2 columns past its list's `(` counts as fitting when the formatter compares the layouts.
- A list whose head is a keyword or is not a symbol lines up its forms under its head, whatever the number of forms. The formatter reads no header shape for it.

A call whose last argument is a `fn` literal and that has an argument before it keeps its head and its earlier arguments on its first line and puts the `fn` on the next line, 2 columns in, when each earlier argument lays out on one line, no comment or kept blank line falls among them, and that first line fits in the width; otherwise it lays out as any other call.

A `fn` that is a keyword's value stays beside its keyword.

A keyword and the form after it share a line, also when the keyword is the list's head.

In a list that breaks, a run of two or more atoms in a row fills lines up to the fill width in the same way, unless the head's shape carries `:one-per-line`.

A list, a keyword pair, a docstring and a multi-line string each end a run.

The formatter sorts the names of each `use`, after its module path, and of each `export` in byte order of their text, and keeps the forms themselves in their written order.

A `use` or `export` whose names carry a comment, or a blank line between them, keeps its written order.

[RFC 0053](../../rfcs/0053-source-formatter.md#recommendation) states the rules with examples, [RFC 0057](../../rfcs/0057-one-line-arms.md) amends them for arms, and [RFC 0067](../../rfcs/0067-trailing-fn-arguments.md) for a call whose last argument is a `fn` literal.

A binding list, the last header form of a form whose shape carries `:bindings`, lays out by pairs of a name and its value.

A binding list with two or more pairs always breaks, with one name and its value per line, each name under the first.

A single pair stays on the form's first line.

A pair never splits across lines: a value that breaks starts on its name's line, and its later lines lay out by its own shape from the value's first column.

A list with an odd number of items lays out by pairs, with its last name alone.

A comment on its own line takes the indentation of the next name and never counts as a pair, a trailing comment after a name moves to the end of that pair's last line, and a comment right after `(` keeps pairs together.

A binding list that is not a list, as in `(let x 5)`, lays out as a call ([RFC 0058](../../rfcs/0058-scoped-let.md#decision)).

The formatter reads shapes without expanding, so a file that reads but does not compile still lays out.

It reads the `header-shape` forms at the top level of the prelude, of the file, and of every module that the file reaches through `use`, following `use` transitively through each module it reads.

Inside a project, it finds each module as the compiler would for that file: a file under `tests/` or `tasks/` reaches the project's source root, a file anywhere in the project reaches the project's libraries, and a `use` inside a library's module resolves against that library.

A file outside a project searches its directory and each parent directory.

`fmt` loads a git library as `knave check` does, fetching a commit that the git store lacks, so a file lays out the same whether or not the store held the library before.

An unreachable host fails within the clone's 5 seconds of silence, like any fetch.

When the project file does not read, or a library cannot be found or fetched, `fmt` prints one warning for that project with the problem, searches only the file's directory and its parents, and exits as if the project had loaded.

When a `use` of the file names a module that `fmt` cannot find, and the project around the file, if any, loads, `fmt` warns `L0263` at the module's path, once per run for each module and search root, the source root in a project or the file's directory outside one, lays out that module's macros as calls, and still lays out the file.

The warning does not change the exit status.

`header-shape` is the one prelude form that the compiler names: the formatter reads files without expanding them, so it recognizes a shape statement by the name of the form that states it ([RFC 0053](../../rfcs/0053-source-formatter.md#decision), decided on 2026-11-04).

Its markers `:docstring`, `:docstring-only`, `:one-per-line`, `:arms`, `:bindings` and `:methods` are the only keywords the formatter names, for the same reason.

A shape names its form by name, so a local that shadows a shaped name lays out as that form.

A form whose shape it cannot find lays out like a call.

A comment on its own line takes the indentation of the form after it, and a trailing comment stays one space after its form, with any `)` that would follow it moved before it.

A `)` takes a line of its own only after a comment on its own line that ends a list, and a comment right after `(` puts every form of its list on its own line.

One blank line separates top-level forms, except that consecutive one-line `use` forms stay together, and so do consecutive one-line `export` forms.

Inside a list, a blank line between two forms stays, at most one in a row.

A string and a number keep their text, except that a docstring's later lines move together, keeping their indentation relative to each other, until the least indented of them sits at the column of the docstring's opening quote ([RFC 0071](../../rfcs/0071-docstring-code-format.md#decision)).

**The formatter lays out the code in docstrings** ([RFC 0071](../../rfcs/0071-docstring-code-format.md)).

`prelude/internal/docstrings` states the docstring syntax once: the arrow `=> ` with its space, and the fence marks, backticks and tildes.

`knave test` and the doc writer use its definitions, and the formatter reads the same values from the note that the module leaves in the saved prelude state, so a bare `=>` is prose and a `~~~` block is a fence to all three.

Docstring code is an example paragraph, as `knave test` reads it: a paragraph outside a fence, other than the docstring's first, that holds a line starting with `=> ` and no line starting with `;`.

It is also the inside of a closed fence whose info string is empty or `knave`.

An example paragraph whose form shares its line with another form is prose, as `knave test` reads it, and code whose laid-out lines would hold a fence line, such as a `~~~` inside a backtick fence, stays as written, because laying it out could close its fence.

Code whose laid-out lines would start with the arrow `=> `, such as a call that takes `=>` as an argument, stays as written too, because the next run would read that line as a result.

Code that holds a string over several lines stays as written too, because the string's later lines are its text and not its indentation.

Prose, a fence that names another language and an unclosed fence stay as written.

Each form of the code lays out as a top-level form does, as if the docstring's left edge sat at column 2, and the code keeps the indentation of its least indented line.

An example paragraph stays tight: the formatter adds no blank line inside it, because a blank line would end the paragraph.

In a fence, a blank line separates top-level forms, as in a file.

A line that starts with `=> `, and each later line indented deeper than the code, is a result: it keeps its text and follows its code directly, and in a fence a blank line separates it from the next form.

Code that does not read, such as an unclosed list or another language in an untagged fence, stays as written, and `fmt` warns `L0109` at its first line without changing its exit status.

A docstring that writes an escape other than `\"` and `\\` stays as written, because the formatter writes the laid-out code back with those two escapes alone.

`knave fmt --check` lists a file whose docstring code is not laid out.

Before it writes a file, the formatter checks that the laid-out text reads to the same forms, comparing docstrings after removing the indentation their later lines share, with the same prose lines, the same code and the same tokens in each code, and that laying it out again changes nothing. A failed check is an internal error that names the file, and the file stays as it was.
