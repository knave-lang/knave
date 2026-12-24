# Colors

## Decide whether to color

**The CLI decides once at start-up, for each output stream, whether to color it** ([RFC 0050](../../rfcs/0050-repl-colors.md)). The diagnostics and the help follow the same decision. The first step that applies decides:

1. `--color always` or `--color never` decides.
2. A non-empty `NO_COLOR` turns color off.
3. A non-empty `CLICOLOR_FORCE` turns color on.
4. `CLICOLOR=0` turns color off.
5. A stream that is a terminal is colored when `TERM` is set and is not `dumb`, when `CLICOLOR` is set and is not `0`, or when `CI` is set.
6. Otherwise the stream is plain.

**`--color auto|always|never` is a global argument, so it MAY follow the subcommand.** The CLI reads it before it parses the other arguments, up to a `--`, so the help and a usage error follow it too. `auto` is the default. A value other than `auto`, `always` or `never` is a usage error, colored by `auto`'s rule.

**`eval --json` never colors, whatever the decision:** an editor parses each `rendered` field.

**The prompt colors two lines of its own:**

| Line | Color | Follows |
| --- | --- | --- |
| the prompt `> ` | bold bright blue, the style of the diagnostics' line numbers | standard output's decision |
| `note: the program exited with code N` | a diagnostic note | standard error's decision |

**On a terminal, the prompt colors the input as it is typed, by standard output's decision.** The colors key on the reader's tokens, so a partial line such as `(defn f "abc` colors too:

| Token | Color |
| --- | --- |
| a string, quotes included, or an unclosed string to the end of the text | green |
| a number, any atom that starts with a digit after an optional sign | yellow |
| a keyword, a symbol `:name` | cyan |
| a comment, `;` to the end of the line | dim |
| parentheses and every other symbol | plain |

**The prompt and `eval` without `--json` color each printed value with the same token colors, by standard output's decision.** `true`, `none` and every other symbol print plain, because the colors key only on the reader's tokens.

- When standard output decides to color, the program's standard output goes through a pipe. The CLI finds each value by the marker of `eval --json`, colors the value, and writes every other byte of the program's output unchanged, as it arrives, so a program's own escape codes and a line it prints before it reads input reach the terminal at once.
- When standard output decides not to color, the program keeps standard output, as under `run`, and each value prints plain. So `knave eval f '(g)' | less` prints the value plain, and a diagnostic on a terminal stays colored.
- The program's standard error never goes through a pipe and never takes a color.

**`knave doc` colors the header and the `--types` line with the token colors, by standard output's decision.** The docstring is Markdown and stays plain. At the prompt, `(doc term)` is the program's output, so the whole page prints plain.
