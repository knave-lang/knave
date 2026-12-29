# Natives

A `rust` form may name its native in one `(native name)` clause, anywhere after its type:

```lisp
(def add
  (rust "{0} + {1}"
    (where ((n number)) (fn (n n) n))
    (native add)))
```

The native is the operation that the interpreter of [RFC 0063](../../rfcs/0063-interpreter.md) runs in place of the template, and the core `RustTemplate` holds its name.

The clause belongs to the kernel form because a prelude macro builds many templates at the call, so no definition's name can stand for them.

The clause changes no Rust that a template emits.

`knave expand` does not print the clause, because a program that holds the printed form could not write it.

Every `rust` form of the prelude and every template that a prelude macro builds has the clause, which the test `every_prelude_template_names_its_native` checks.

Templates that do one operation share its name, as the empty and the filled `vec` do.

A template that calls a function and a template that gives the function as a value share the name too, as the two templates of `count` do, because their arguments tell them apart.

A `text-view` template has no native, because its kernel form has no place for one. The interpreter runs the view of a row that the prelude embeds as its lent value, because an owned text and its view are one value there. A view that a program's own row places is a `rust` template that the program writes, so the interpreter refuses it.

The hidden command `knave interpret` finds the native of each template that `main` reaches before it runs anything. A native name that the interpreter does not know, a native given types or a template that it does not compute with, and a template without a native are `L0607`.

Only a module that the compiler embeds in the prelude writes the clause: a clause that a program or its macro writes is `L0265`, in a program's own module under `prelude/` too.

The module that wrote the word `native` decides, so a program's macro can still move a clause that it takes from the expansion of a prelude call.

For the same reason, the compiler accepts a clause whose word `native` a program's macro builds with `module-symbol` from a prelude module.

A second clause is `L0210` in the prelude.

A form with a clause that a program wrote is `L0265`, however many clauses it has.

In `(native "template")` the second part is a string, so the clause is an ordinary one whose target is a type named `native`.
