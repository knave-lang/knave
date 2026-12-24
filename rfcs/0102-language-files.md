# RFC 0102: One file per topic for the language's rules

**Status:** Proposed
**Date:** 2026-12-24

## Problem

`docs/language.md` holds the rules in force of the language and of the Rust it emits. On main at `9e93f38dd` it holds 71,127 words. Its longest line holds more than 17,000 characters, and 235 lines outside code blocks pass 400 characters. `AGENTS.md` tells an agent to read the file before a change to the language, so each such session reads all of it. The file grew from 57,882 words on 2026-12-05.

Git merges by line, so two pull requests that change different rules of one line conflict. The rule on closures is one line, and so is the rule on loans. Ten open pull requests change this file. Among the seven of them that merge into main without a conflict in it, ten pairs conflict with each other in it.

This RFC is about the reference for people and agents who build the compiler. `docs/reference/` stays the reference for users, and neither moves into the other.

## Options

### One file per topic, with `docs/language.md` as the index

The rules move to 44 files in `docs/language/`. `docs/language.md` stays, as an index of 688 words that says which file holds which rules. The [prototype index](0102-language-files/index.md) is the proposed text. Its links resolve from `docs/`.

### One file per section of today

Each `##` section becomes a file. Ownership alone would hold 13,000 words, so a change to closures would still read all of Ownership, and its pull requests would still meet in one file.

### Keep one file and tell the agent to read one section

An agent would search for its section. No check can hold a section to a size, and nothing says which of two sections holds a rule. References at call sites and Adjustment both state the same decision today.

## Recommendation

Take one file per topic, in the files, sizes and order below.

### Files

The sizes are words, measured on the output of the [prototype script](0102-language-files/split.py) over main at `9e93f38dd`, before any duplicate is cut. The index holds the topic of each file.

| Group | Files and words |
| --- | --- |
| Language | `syntax` 1,437, `types` 1,939, `literals` 984, `infer` 1,260, `functions` 1,889, `structs` 1,999, `enums` 1,799, `match` 1,023, `try` 446, `traits` 1,750, `growing-types` 878, `modules` 717 |
| Ownership | `parameter-modes` 2,569, `adjustment` 2,301, `arguments` 2,181, `moves-and-updates` 1,895, `loans` 2,646, `lifetimes` 1,850, `closure-kinds` 551, `closure-parameters` 1,772, `closure-captures` 968 |
| Prelude | `standard-types` 268, `collections` 1,503, `io-and-time` 887, `printing` 1,040, `prelude-names` 299 |
| Macros and docs | `macros` 1,778, `code-module` 2,733, `docstrings` 2,774, `documentation-pages` 1,867 |
| Rust | `kernel-forms` 2,834, `rust-templates` 2,863, `rust-types` 1,912, `emitted-rust` 825 |
| Projects and commands | `project-file` 817, `project-commands` 2,869, `tasks` 2,214, `libraries` 671, `eval` 1,074, `prompt` 1,343, `colors` 531, `tests` 2,867, `lints` 2,575, `source-formatting` 1,952 |

The 44 files hold 71,350 words. The largest holds 2,869, and the index 688.

### The rule that places a rule

**Write each rule in exactly one file: the first row of the index, from the top, whose "Holds" cell covers the rule.** Another file that needs the rule links to it. The rows run from the narrowest subject to the widest, so the first match is the most specific file. A rule on the borrow that a returned closure holds goes to `closure-captures`, though `loans` and `functions` also cover part of it. If no row covers a rule, the change adds a file and its row.

### Where each section goes

The [placement table](0102-language-files/placement.txt) is exact: each row names the text that starts a passage, the file that takes it and its new heading. The script reads that table. A passage runs to the next row, so every line of the source has one destination, and the script stops if a row's text is missing or out of order. A comparison of the words before and after found only heading text and list markers changed, and the first cell of a table row repeated before each sentence that moves out of the row.

| Section today | Files |
| --- | --- |
| Introduction | `syntax`. Its principles are cut |
| Syntax, Atoms, Meaning | `syntax` |
| Kernel forms | `kernel-forms`, with the reason for each kernel form that a later section states today |
| Module bodies, Modules | `modules` |
| Bodies, 8.4 Loops | `functions` |
| Types | `types` |
| Literals | `literals` |
| Type texts | `infer` |
| Standard types | `standard-types`, `printing` |
| Printed forms | `printing`, `collections`, `io-and-time` |
| Structs, Field keywords, 8.2 Struct traits | `structs` |
| Ownership: Modes, Copy types, Written types | `parameter-modes` |
| Ownership: Adjustment, Bare text | `adjustment` |
| Ownership: Call sites, Dereferences, Shared parameters, Function values, Reborrows, Mut borrows, Call order | `arguments` |
| Ownership: Fields, No hidden copies, Moves, Assignment, Value updates | `moves-and-updates` |
| Ownership: Struct traits | `structs` |
| Ownership: Borrowed results | `lifetimes` |
| Ownership: Stored borrows, Loans, rustc | `loans` |
| Ownership: Closures | `closure-kinds`, `closure-parameters`, `closure-captures` |
| Macros, Hygiene | `macros` |
| Keyword parameters | `functions`. Its passage on `defmacro`, `template` and `defrule` goes to `macros` |
| Docstrings, Module docstrings | `docstrings` |
| Documentation pages, Header shapes | `documentation-pages` |
| The `code` module | `code-module` |
| Projects | `project-file`, `project-commands`, `tasks`, `libraries` |
| Evaluation | `eval` |
| The prompt | `prompt` |
| Colors | `colors` |
| Tests | `tests` |
| Rust interop | `rust-templates`, `rust-types` |
| Panic locations, Formatting, Names in Rust | `emitted-rust` |
| Lints | `lints` |
| Source formatting | `source-formatting` |
| Names | `prelude-names` |
| Status | Cut, except its last paragraph, on what a program may leave out, which goes to `types` |
| 8.1 References at call sites | `adjustment`. Its passage on borrows of temporaries goes to `loans` |
| 9 Enums and `match` | `enums`, `match` |
| 9.1 Propagating errors with `try` | `try` |
| 10 User-defined traits | `traits`, `growing-types`. Its passage on `display` goes to `printing` |
| 11 Written lifetimes | `lifetimes`. Its passage on borrows of locals goes to `loans` |

### Text to cut

**The split cuts 272 words that state no rule in force or that another file states:**

- The five principles of the introduction, because `AGENTS.md` states them.
- The milestone table of Status and the sentence under it, because every milestone is done.
- The title, because the index carries it.

**A later pull request cuts text that another place states as a rule.** A test shows one case of a rule, so a test alone never replaces a rule's text. Before a cut, compare the two texts clause by clause, and first move to the other place each clause that it lacks.

| Text | Words | Stated by |
| --- | --- | --- |
| The lint table's text for `unused-binding`, `unused-parameter`, `unreachable-definition`, `unused-import` and `exported-for-tests`. Each row keeps its code, its name and a pointer to `knave doc <name>` | 916 | the lint's docstring in `prelude/lint.knv` |
| The examples of borrows that the `L0512` check does not report, in `closure-parameters` | about 480 | `explanations/L0512.md` |
| The table of `deftype` and `deftrait` mistakes, in `rust-types` | 136 | `explanations/L0339.md` to `L0345.md` |
| The two statements of the traits that a struct infers, in `structs` | about 110 | each other |
| The two statements of adjustment, in `adjustment` | not measured | each other |

The `unreachable-definition` docstring does not state the second label at the first reader, so that clause moves first. `docs/reference/bindings.md` states what `let`, `set!` and `def` do, and today's file already links to it instead of restating it. The `code` module's table stays, because `knave doc` has no page for those built-ins.

### What an agent reads

Today each change reads 71,127 words. The counts after the split include the 688 words of the index, and precede the later cuts.

| Change | Files | Words after |
| --- | --- | --- |
| A new kernel form for control flow | `kernel-forms`, `functions` | 5,411 |
| What a returned closure captures | `closure-captures` | 1,656 |
| Any rule on closures and their borrows | the three closure files, `loans` | 6,625 |
| A prelude function over collections, written as a `rust` template | `collections`, `prelude-names`, `rust-templates` | 5,353 |

The open pull requests show the same. Of the seven that merge into main without a conflict in this file, four change rules of one file after the split, two of two files, and one of three.

### Limits and the check

**Three limits hold, as decision rm-69bc sets them:**

| Limit | Value | Largest at the split |
| --- | --- | --- |
| Words in a file of `docs/language/` | 3,500 | 2,869 |
| Words in the index | 1,000 | 688 |
| Characters in a line outside a fenced block, in both | 400 | 50 lines pass it, and the build rewrites them |

`cargo xtask file-sizes` checks them, so `cargo xtask prepush` and CI's `File sizes` step run them with no new job. A `LanguageRulesCensus` in `xtask/src/` measures each limit with the `Ratchet` that holds the limit on Rust files. A pull request that adds a file over a limit, or grows one, fails unless a commit carries the `Rise-Accepted:` trailer that the project owner approves.

**A line of more than 400 characters becomes one paragraph per sentence.** Two changes to two sentences then merge without a conflict, and a diff shows the sentence that changed. In a table, the sentences after the first of a long cell move under the table. The script does this, and it leaves a line over the limit only where it finds no sentence end to split at.

**The build rewrites the 50 lines that the script leaves over 400 characters.** The count covers the script's output outside code blocks. A line counts with its list marker, its indent and, for a sentence that moved out of a table row, the row's first cell. A table row counts as one line with all its cells.

| Source of the line | Lines |
| --- | --- |
| A sentence of a paragraph | 19 |
| A sentence of a list item | 28 |
| A sentence that moved out of a table row, in `rust-templates` | 2 |
| A whole table row, `rust-trait` in `kernel-forms`, in which no sentence passes the limit | 1 |

**Four of these sentences can be read in two ways, so a rewrite could change the rule.** The build settles each reading from the compiler's behavior before it rewrites the sentence:

| File | Start of the sentence | Unclear |
| --- | --- | --- |
| `adjustment` | "A written `(ref string)` parameter that the body only reads as a view" | whether a parameter of a function used as a value, and one of a trait method, are cases of text that "leaves the body" or exceptions of their own |
| `closure-captures` | "A closure that reaches the result of a function or of a closure" | whether "directly or through another closure" covers all three exceptions or only the last |
| `docstrings` | "The prelude documents `str`, `get`, `push!`" | whether "that no `defmacro` or `defn` defines this way" covers every module named or only the second group |
| `loans` | "When the function's own result type can hold a closure" | whether "unless another call makes `first-of` generic over its result" limits the rule or only its example |

Three tests in `tests/stages.rs`, named `reference_...` so that the present filter selects them, hold the rest:

- Each file of `docs/language/` has one row in the index, and each row names a file.
- Each link from a file of `docs/language/` or from the index to another file or heading of the reference or of `docs/language/` resolves. This extends `GuideLinks`, which reads only `docs/language.md` today.
- Each error names the file that holds the broken link.

### Files that name `docs/language.md`

| File | After the split |
| --- | --- |
| `AGENTS.md`, on a new kernel form | `docs/language/kernel-forms.md` |
| `AGENTS.md`, Reference files table | keeps the row for `docs/language.md`, and says to then read each file whose row in that index covers the change |
| `AGENTS.md`, limits | adds "NEVER raise a limit of `LanguageRulesCensus` without the project owner's approval", beside the rule on `MAXIMUM_PRODUCTION_LINES` |
| `AGENTS.md`, table of tests | the row for `docs/reference/` also covers `docs/language/` |
| `docs/diagnostics.md`, on colors | `docs/language/colors.md` |
| `expand/src/diagnostic/explanation.rs`, the message of a test | `docs/language/docstrings.md` |
| `tests/support/guide_links.rs` | the index and every file of `docs/language/` |
| `tests/stages.rs`, two expected messages | the file that holds the link |
| `rfcs/README.md` | the index for the current rule in general, and a file of `docs/language/` for an RFC's link |
| `rfcs/template.md` | `../docs/language/<file>.md#<anchor>` |
| `docs/language.md`, its links to `reference/` and `rfcs/` | one folder deeper in each new file, which the script does |
| 53 numbered RFCs | unchanged, as listed below |

No file under `skills/` names it. `flake.nix` does not name it, but its `agent-docs` check requires a row in `AGENTS.md` for each Markdown file under `docs/`. The build makes that check accept a file of `docs/language/` that has a row in `docs/language.md` instead. Forty-four more rows in `AGENTS.md` would load in every session.

**The numbered RFCs keep their links to `docs/language.md`.** `rfcs/README.md` forbids an edit to an accepted RFC beyond its status line. The path still opens the index. An old anchor names no heading there, so the reader lands at the top of the index and picks the row. The files behind each RFC's links are:

| RFC | Files that hold its rules after the split |
| --- | --- |
| 0000 | adjustment, loans, structs, macros, functions, enums, match, types, try, kernel-forms, rust-templates, rust-types, emitted-rust, traits, growing-types, printing, parameter-modes, arguments, moves-and-updates, lifetimes, closure-kinds, closure-parameters, closure-captures, standard-types, collections, io-and-time |
| 0038 | the index: names the file with no section |
| 0039 | structs, functions |
| 0040 | types, rust-templates, rust-types |
| 0041 | docstrings |
| 0042 | docstrings |
| 0043 | adjustment, loans |
| 0044 | docstrings |
| 0045 | standard-types, printing, collections, io-and-time, rust-templates, rust-types |
| 0046 | prelude-names |
| 0047 | the index: names the file with no section |
| 0048 | the index: names the file with no section |
| 0049 | eval |
| 0050 | eval |
| 0051 | prompt |
| 0052 | docstrings |
| 0053 | source-formatting |
| 0054 | kernel-forms |
| 0055 | code-module, documentation-pages |
| 0056 | tests |
| 0057 | source-formatting, documentation-pages |
| 0058 | kernel-forms, functions, macros, documentation-pages, eval, source-formatting, try |
| 0059 | kernel-forms, standard-types, printing, collections, io-and-time, structs, macros, functions, docstrings, code-module, modules, eval, rust-templates, rust-types, prelude-names, enums, match, traits, growing-types |
| 0060 | parameter-modes, adjustment, arguments, moves-and-updates, loans, lifetimes, closure-kinds, closure-parameters, closure-captures, structs, functions, rust-templates, rust-types, prelude-names, kernel-forms |
| 0061 | project-file, project-commands, tasks, libraries, modules, tests, rust-templates, rust-types, prelude-names |
| 0062 | the index |
| 0063 | eval |
| 0065 | parameter-modes, adjustment, arguments, moves-and-updates, loans, lifetimes, closure-kinds, closure-parameters, closure-captures, structs |
| 0066 | project-file, project-commands, tasks, libraries |
| 0067 | source-formatting |
| 0068 | tests |
| 0069 | lints, project-file, project-commands, tasks, libraries |
| 0070 | emitted-rust, functions, literals, the index: the anchor names no heading today, standard-types, printing, collections, io-and-time, docstrings |
| 0071 | source-formatting, documentation-pages |
| 0072 | code-module |
| 0073 | lints |
| 0074 | types |
| 0075 | types |
| 0076 | documentation-pages, docstrings |
| 0077 | structs, types, parameter-modes, adjustment, arguments, moves-and-updates, loans, lifetimes, closure-kinds, closure-parameters, closure-captures, emitted-rust, traits, growing-types, printing, kernel-forms |
| 0078 | types, kernel-forms, literals, infer, standard-types, printing, collections, io-and-time, parameter-modes, adjustment, arguments, moves-and-updates, loans, lifetimes, closure-kinds, closure-parameters, closure-captures, structs |
| 0079 | project-file, project-commands, tasks, libraries |
| 0080 | tests, lints |
| 0081 | project-file, project-commands, tasks, libraries |
| 0082 | project-file, project-commands, tasks, libraries |
| 0083 | project-file, project-commands, tasks, libraries, lints |
| 0084 | lints, project-file, project-commands, tasks, libraries |
| 0085 | project-file, project-commands, tasks, libraries, emitted-rust, types |
| 0086 | project-file, project-commands, tasks, libraries |
| 0087 | kernel-forms |
| 0088 | parameter-modes, adjustment, arguments, moves-and-updates, loans, lifetimes, closure-kinds, closure-parameters, closure-captures, structs |
| 0089 | infer |
| 0090 | emitted-rust |

### How the split lands

The pull request of the split has these commits:

1. **The move.** The script writes `docs/language/`, and the index replaces `docs/language.md`. The commit changes no other file except the prototype's folder, and no hand edits its output.
2. **The rest.** The 50 long lines, the cross-references by section name such as "see Hygiene" and "the Adjustment bullet", the files in the table above, and the tests.
3. **The limits.** The census in `xtask/`.

Just before the merge, the author runs the script again on the head of main, so a pull request that merged in between loses nothing. The project owner merges the split when no other pull request that changes the file is about to merge.

**Each pull request open at that time carries its own edits over with the same script.** `<move>` is the hash of the first commit:

```sh
git merge <move>^
git show HEAD:docs/language.md > /tmp/language.md
git checkout <move> -- docs/language.md rfcs/0102-language-files
python3 rfcs/0102-language-files/split.py /tmp/language.md rfcs/0102-language-files/placement.txt docs/language
git add docs rfcs/0102-language-files
git commit -m "Split the language rules by topic"
git merge -s ours <move>
git merge origin/main
```

`git merge -s ours` is safe here only because the branch already holds the whole tree of the move, with its own edits placed by the same script. A conflict can arise only in the first merge, where it would arise today, or in the last one.

The prototype tested this on the ten open pull requests, with main at `9e93f38dd`:

- Six port with no edit by hand: #1052, #1051, #1050, #1044, #1040 and #1026. Each went through the commands above in a scratch clone and ended with changes only in the files of the rules it changes.
- #1062 rewrites the start of one passage, so the script stops and names the row. With that row's text changed to the new start, it ports.
- #1022, #795 and #785 already conflict with main in `docs/language.md`, and resolve that first.
- Of the ten pairs that conflict today among the seven that merge into main, two still conflict after the split, both in `loans`.

## Build items

1. **Split `docs/language.md` by topic.** The three commits above, in one pull request, so that no agent meets the files without the index, the tests or the limits.
2. **Cut the text that another place states.** The table under "Text to cut", after item 1.
3. **Delete the script and the placement table** of `rfcs/0102-language-files/`, once no open pull request predates the split.

## Decision

The project owner settled both questions on 2026-12-24:

1. **The files (decision rm-ec07, option `topic-files`).** `docs/language.md` becomes the index over the 44 files of `docs/language/`, as this RFC lays them out. The numbered RFCs keep their links to the index, where an old anchor names no heading.
2. **The limits (decision rm-69bc, option `three-limits` with one change).** A file holds at most 3,500 words, the index 1,000 words, and a line outside a code block 400 characters. This RFC first proposed 600 characters. The owner found that loose, because the typical sentence of `docs/language.md` holds about 110 characters.

## Rejected options and why

- **One file per section of today:** Ownership stays at 13,000 words and keeps the conflicts.
- **One file, read by section:** no check can limit what an agent reads, and pull requests keep meeting in one file.
- **Rows for the 44 files in `AGENTS.md`:** they load in every session, also in those that change no rule of the language.
- **A line limit with line breaks inside a paragraph:** the edit of one sentence would then depend on where its paragraph wraps. A paragraph per sentence has one line per rule.
- **A move by hand:** nobody could check 71,000 words, and each open pull request would need its own port by hand.

## Rule

[docs/language.md](../docs/language.md). The build adds the rule that places a rule, and the index.
