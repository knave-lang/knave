# Modules

## Module bodies

A module body is expanded in two passes:

1. Each top-level form is expanded in order until its head is a definition form: `def`, `type`, `struct`, `enum`, `derive`, `rust-trait`, `rust-type`, `mismatch-help`, `text-view`, `trait`, `impl`, `use`, `export` or `do`. The names it defines are registered. A `def` whose value is a `macro` is evaluated right away.
2. `def` values, types, `impl` forms and `export` lists are expanded.

[Bindings](../reference/bindings.md#what-may-sit-below-its-use) states what these passes let sit below its use. An `impl` resolves its trait and its implementor in the second pass, so it may sit above the trait, the type or the `use` that it names.

A top-level `def` that is not a function emits a `const` when its value is a literal, a `def` of such a value, or a call whose callee and arguments are such values, and a `std::sync::LazyLock` `static` otherwise.

A `rust` template counts when the text that the call uses, the clause that the call selects or else the template, calls no function, method or macro, so `(def flag (even? 4))` emits `const FLAG: bool = 4_i64 % 2 == 0;`, while an `even?` of a `u8`, whose clause calls `is_multiple_of`, emits a `static`.

A use of a `static` emits `*NAME`, and a method receiver or a field owner emits `NAME`.

A call of a function, a closure or a function value that borrows a `static` as a shared argument emits `&NAME` when the parameter's type names no type parameter, and Rust's deref coercion reaches the value, so `(first-year fallback-years)` emits `first_year(&FALLBACK_YEARS)`.

Every other borrow of a `static` emits `&*NAME`, because Rust infers a type parameter from the argument as written.

## Files, imports and exports

- One file is one module. `(use text/format pad-left)` loads `text/format.knv` relative to the source root and binds `pad-left`. The source root is the project's source root (see [Find the project and its files](project-commands.md#find-the-project-and-its-files)), or else the entry file's directory.
- Every part of a `use` path is a name: a `.` or `..` part, a leading, trailing or doubled `/` and an absolute path are `L0260`. `(use ./text/format)` is `L0260`, whose help writes the module path that loads the file the path leads to, here `text/format`.
- Each file loads as one module: a `use` whose module path reaches a file that another module path already loaded, through a folder that is a symbolic link or the folder of a library inside the source root, binds to that module.

  The spelling to drop is `L0261` when it is in the program's own files and the other spelling is not in code that a command generates, such as the entries of `knave test`; a `use` in a library's files is not reported.

  Its help writes the path to keep: the library's path if one of the two is a library's, else the first path.

  One exception keeps a library apart: when code that a command generates loads a library's file by a local path, such as the task tree or `knave test .`, and the library loads it by its own path, the two load as separate modules, in either order.

- A name is private to its file until an `(export ...)` lists it. `export` can list imported names, which re-exports them.
- Exporting a struct makes all its fields public: every module that imports it can read, build and update it, and its emitted Rust fields are `pub`.
- The fields of a struct that no `export` lists are private to its module, and each field label belongs to the module that wrote it.

  A label that another module wrote is `L0482`, `` the field `:x` of `point` is private to `geometry/point` ``, in a read of a value of known type, in an update by `new`, `assoc` or `update` and in a `set!`. An update of several private fields is one error, whose note names the others.

  A label in a macro's template belongs to the macro's module, so an exported macro may read a private struct of its own module. A field that a template declares, in a struct that the macro defines, is also open to the macro's module.

  A read by name or a `has` bound, on a value whose type a call fixes, may also read a struct that the calling code sees, as [Structs](structs.md) says. Otherwise the call is `L0482`.

  Another module may still hold a value of the struct and pass it along.
- Every user module imports the prelude. An explicit `use` shadows a prelude name.
- Every prelude module imports the kernel.
- The embedded modules under `prelude/internal/`, such as `prelude/internal/macros` and `prelude/internal/syntax`, are internal to the prelude.

  They hold helpers of the prelude's own forms, and only a module that the compiler embeds in the prelude can import them: a `use` of one anywhere else, a program's own module under a `prelude/` directory included, is `L0255`, which names the module as internal.

  A program's own module under `prelude/internal/` is an ordinary module.

  Importing one of their names from a public prelude module is the missing-export error, which says that the name is internal to the prelude and points to a prelude definer instead, and no missing export of an embedded prelude module suggests editing its `export` list.

  `prelude/macros` re-exports `docstrings-key` for user definers.

- Import cycles are an error.
