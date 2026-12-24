# Libraries

## Libraries by path

**A library is a project that other projects list under `libraries`.**

Its `:path` resolves from the project file that lists it, and the compiler reads the library's own project file for its `:lib` and its own libraries.

A `:path` with no project file is `L0723`, labeled on the entry that lists the library.

A library whose `:lib` names no file loads all the same, and a `use` of its root module is `L0262`, labeled on the `use`, because only that form needs the file.

- A library's name is kebab-case, `L0721`, and is not `prelude`, `kernel`, `code` or `project`, `L0720`, because `(use prelude)`, `(use kernel)`, `(use code)` and `(use project)` never load a library's root module.
- `(use hints)` loads the library's root module, the file `:lib` names. `(use hints/labels label)` loads `labels` from the directory of `:lib`.
- Inside a library, `use` resolves from the directory of its `:lib`, and the module's path in the program takes the library's name as its prefix, so `labels` inside `hints` is `hints/labels`. `prelude`, `kernel` and `code` modules keep their paths. A module belongs to a library when it was loaded from that library's files, so a program module never takes a library's prefix.
- A program or a library reaches only the libraries its own project file lists. A `use` of a library that only another library lists is `L0252`. A program module of that name would share the library's module path, so a local module or directory named as a library that only another library lists is `L0253`, which names both.
- A library's name takes precedence over a local module or directory of the same name, and the clash is the warning `L0251`, once per hidden module.

  When `knave test`, `knave task` or `knave check` reads a folder of test or task files, or `knave doc --write` reads the source root, a file there whose module path starts with the name of a library the project lists is `L0258` instead, with a help to rename it, because the library loads in its place: the file's tests or tasks would never run, and its page would document the library.

- One library name at two sources is `L0722`, which labels both entries.

## Libraries from git

**A `:git` library is checked out by commit into `$XDG_CACHE_HOME/knave/git/<commit>`, or `~/.cache/knave/git/<commit>` without the variable.** Every command that finds the project fetches a missing commit with `git`, so `check` does too, and a commit already in the store needs no repository.

- A relative local `:git` path resolves from the project file that lists the library.
- A repository or commit that `git` cannot check out is `L0725`, labeled on the library's entry with git's message as a note.
- The clone runs with `--progress`. When it prints nothing for 5 seconds, as against an unreachable host, it stops and the library is `L0725` with that wait as its note. A clone that keeps printing progress runs as long as it needs.
- No `git` on `PATH`, no cache directory, or a store that cannot be written is an environment error.
- A `:git` value that starts with `-` is `L0727`. Git runs with the URL after `--`, with `GIT_ALLOW_PROTOCOL` set to `file:git:http:https:ssh`, with no terminal prompt, and with `ssh -o BatchMode=yes` unless `GIT_SSH_COMMAND` is set. The store keys a commit by its lowercase hash.
- A library fetched from git, and every library it lists, may name only paths inside its own checkout: a `:lib`, a `:path` or a local `:git` that is absolute or leaves the checkout through `..` is `L0728`, labeled on the library's entry.

  A library listed by a git library takes that checkout's bounds if it is a `:path` library, and its own checkout's if it is a `:git` library.

  A module file of such a library that resolves outside the checkout through a symbolic link is `L0254`, labeled on the `use`, and a crate `:path` of such a library outside the checkout is `L0728`.
