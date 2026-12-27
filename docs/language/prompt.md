# Prompt

## Run inputs at the prompt

`knave repl` reads inputs from standard input. `knave` with no command starts the same prompt, and takes the global arguments such as `--color`. Its only state is a buffer of the definitions entered so far, as text. Each form is one input, so a line of three forms is three inputs, and each input is its own source, named `<input N>`.

- The expander classifies each input. An input that a file accepts at its top level, `use` included, is a definition. Any other input is an expression.
- A definition replaces every earlier input that defines or imports a name it defines or imports, and takes the place of the first one. The redefinition takes effect, even when it drops a name ([RFC 0051](../../rfcs/0051-repl-redefinition.md)).
- An expression runs as one form of `eval` against the buffer, and its result prints by the table of [results](eval.md#run-forms-with-knave-eval), so `(infer (vec 1 2))` prints the string `"(vec int)"`, quoted. A program that panics or exits nonzero gets a `note` with its exit code, and the buffer keeps its definitions.
- `--root <directory>` resolves `use`. It defaults to the project's source root inside a project, and otherwise to the current directory.
- While the reader reports an unclosed list, `L0101`, or an unclosed string, `L0103`, the prompt reads the next line into the same text. Any other reader error rejects the text at once.
- On a terminal, the prompt is `> `. Piped input shows no prompt.
- The end of input quits with exit code 0, also after failed inputs. An unclosed list or string at the end of piped input is reported first.

**On a terminal, the prompt edits the line and keeps a history** ([RFC 0047](../../rfcs/0047-first-repl.md)).

Piped input reads plain lines.

So does a terminal whose `TERM` is `dumb`, `cons25` or `emacs`, which the line editor does not support: there the prompt shows `> `, a continuation line shows two spaces, an unclosed list or string at the end of input is reported, Ctrl-C while typing drops the line, and Ctrl-C while rustc, rustfmt or the program runs acts as below.

| Key | Effect |
| --- | --- |
| arrows, Home, End, Backspace, and the Emacs keys such as Ctrl-A and Ctrl-E | move and edit within the text |
| Up and Down | step through the history |
| Enter | ends the text while the reader reports no unclosed list or string |
| Enter inside an unclosed list | inserts a newline and two spaces into the text, at any depth |
| Enter inside an unclosed string | inserts a bare newline into the text |
| Ctrl-C while typing | drops the text, finished or not, and shows a new prompt |
| Ctrl-C while rustc, rustfmt or the program runs | stops it, prints `interrupted`, skips the rest of the text's inputs, and keeps the definitions |
| Ctrl-C while the front end handles an expression | lets it finish, skips rustc, prints `interrupted`, and skips the rest of the text's inputs |
| Ctrl-D at an empty prompt | quits with exit code 0 |
| Ctrl-D in a text that is not empty | deletes the character under the cursor, if any, and never quits |

- The two spaces after Enter are text, not a prompt: the input holds them, and a diagnostic counts them in its columns.
- A bracketed paste of several lines shows once, as one text, with no spaces inserted, and Enter ends it. Lines typed while an input runs wait for the next prompt.
- The history holds the last 1000 texts, in `$XDG_STATE_HOME/knave/history`, or in `~/.local/state/knave/history` when `XDG_STATE_HOME` is unset or empty. The prompt adds each text to the file as it is entered.
- If neither variable is set, or the file cannot be read or written, the prompt works without history and prints one `note` that says why.
- If the prompt cannot catch Ctrl-C, it prints one `note` that Ctrl-C will end the session.
- A rustc or rustfmt that Ctrl-C stops reports no diagnostic and no note, under every command, whether it dies of the signal or catches it and fails, as rustc does. A command other than `repl` then exits with code 130, the code that a shell shows for a program that Ctrl-C stops.

**A definition takes effect, and each earlier input that no longer checks is set aside.** The prompt checks the buffer as `check` checks a file, and locates each error at one input:

1. An error whose primary label, or one of whose `in this macro call` labels, lies in the new input is the new input's.
2. Otherwise the error is located at the input of its outermost `in this macro call` label, then at the input of its primary label, then at the earliest input whose `use` reaches the file of its primary label.
3. An error located at no input, as one in the prelude, is the new input's. Secondary labels never decide.

If an error is located at the new input, the prompt rejects the input, prints those errors, and keeps the buffer as it was.

If errors are located at earlier inputs, the prompt sets each of those inputs aside and checks again.

A round removes at least one input, so the check ends.

Once the buffer checks, the new input joins it, and the prompt prints one `L0249` for each input set aside, for each replaced input that binds a name the new input does not, and for each replaced input that documents a term a new lone `document` does not, with the new input's own warnings, as one report.

A lint whose level in the project's `lints` section is `deny` rejects the input as an error does: the prompt prints the denied lints alone and keeps the buffer as it was.

`L0249` names the input's names, at most three and then `and N more`, or the input's source when it bound none.

It carries the error that set the input aside as its own label, a note and helps, or for a dropped name the note that the new input replaced it, and ends with the help to enter the names again.

For a dropped document it names the terms left behind, notes that a `document` of the replacing term replaced the input that documented them, and ends with the help to enter the `document` of those terms again to keep it.

**The prompt records each name that leaves the buffer,** in its namespace, and an `L0201` for a recorded name gets a note: `` `<input 4>` set aside `greet`: cannot find `karl` in this scope ``, or, for a name an input stops binding while it still checks, `` `<input 3>` no longer defines `foo` after `<input 4>` ``.

A rejected input changes no record, and its `L0201` for a name of an input it would set aside reads `would set aside`.

After each definition that joins, the prompt forgets the record of each name the buffer binds.

An expression never changes the buffer. After a module file changes on disk, an expression's error located at an earlier input gets the help `enter a definition to set aside the inputs that no longer check`, and the next definition sets those inputs aside.

**The prompt differs from a file in three ways:**

1. An input that is not a definition runs once, as the body of a generated `main`. A `(local x 5)` there binds for that input only and prints nothing, and a value that outlives one input is a `def`.
2. A definition replaces the earlier definition of the same name, where a file reports `L0203`, and sets aside each earlier input that no longer checks.
3. Each definition is checked when it is entered, so it comes after the definitions it uses. Mutually recursive functions go in one input, as `(do (defn even? ...) (defn odd? ...))`.
