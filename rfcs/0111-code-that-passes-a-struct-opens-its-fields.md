# RFC 0111: Code that passes a struct opens its fields to a read by name

**Status:** Accepted
**Date:** 2026-12-28

## Problem

The fields of a struct that no `export` lists are private to its module. A read by name in a library, as in `(defn hello (x) (str "hi " (:name x)))`, names no struct, and its label belongs to the library. If only the label's module counts, the library cannot read any struct that its caller keeps private:

```lisp
(use lib/greet hello)

(defstruct user
  :name string
  :age int)

(defn main () (println (hello (->user (str "Ada") 3))))
```

The program would be `L0482` until the app exports `user`, although the app can read `:name` itself and chose to pass the value. An app has no other reason to export the struct.

RFC 0077 left the opposite gap. It checked no visibility at all, so a module could read a private field of any struct by passing the value to a library reader.

## Options

### Label module

A read by name may read only the structs that the label's module sees. The program above is `L0482`, and the app must export `user`:

```lisp
(export user)
```

### Any struct

A read by name reads any struct with the field, as RFC 0077 says. The program above runs. So does a program that passes another module's private struct to `hello`:

```lisp
(use lib/greet hello)
(use own/p origin)

(defn main () (println (hello (origin))))
```

### Passing module

A read by name may read a struct if the label's module sees it, or if the code that passes the value was written in a module that sees it. The first program runs with no `export`. The second is `L0482` at `(hello (origin))` when `own/p` keeps the struct private.

The emitted Rust of the first program does not depend on the option that accepts it:

```rust
fn hello(x: &User) -> String {
    format!("hi {}", x.name)
}
```

## Recommendation

Passing module. A private field protects a struct from code that its module did not write. Code that sees the struct can read the field in place, so passing the value to a function that reads it reveals nothing new. Code that does not see the struct gains no way around the rule.

## Decision

The project owner chose the passing module option on 2026-12-28. This RFC supersedes RFC 0077 where that RFC says that a read by name checks no visibility: its refinement on structs across modules, and its rejection of candidates limited to the structs that the reading module sees.

- The rule covers a read by name and a written `has` bound, whatever number of structs with the field the label's module sees, none and one included.
- Through a chain of generic functions, the call that fixes the type of the struct decides. A function in the middle of the chain names no struct, so its module does not count.
- The code that passes the value belongs to the module of the definition that holds the call. When a macro's template wrote the call, it also belongs to the macro's module, because both the macro and its user chose the call.
- A function passed as a value, and the type parameter of an `impl`, follow the same rule at the use that fixes the type.
- A struct that a read yields from a field of another struct is judged at the call that passed the outer struct.
- The error is `L0482` at the call that fixes the type, with a second label at the read, because the author of the call is the one who can change the program. Each read reports each struct once.
- A read of a value whose type its own definition knows, an update and a `set!` keep the rule of the label's module.

## Rejected options and why

- **Label module:** a library function could read no private struct of its caller, so an app would export its structs only to call a library.
- **Any struct:** a module could read every private field through one library function, so a private field would protect nothing.

## Rule

[docs/language/structs.md: Structs](../docs/language/structs.md)
