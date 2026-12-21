### 4.6 The interpreter's host

Today `Host` has eight getters, each returning `Option<&mut dyn Facet>`, which forces one value to implement every facet; `MacroHost` would carry all eight, 9 non-private methods with `new`. This design puts the request-as-receiver pattern on the host as well. `Host` has one method, generic over the group, and each group handles its own lending per host, the way the Rust compiler's proc-macro bridge dispatches each typed request to the server method for it:

```rust
// interpret/host_group.rs, interpret/lent.rs, interpret/host.rs
pub trait HostGroup {
    type Facet<'f>: ?Sized;
}

impl HostGroup for dyn Warnings {
    type Facet<'f> = dyn Warnings + 'f;
}

pub trait Lent<H>: HostGroup {
    fn lend<T>(_host: &mut H, _use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T) -> Option<T> {
        None
    }
}

pub trait Host: Sized {
    fn lend<G: ?Sized + Lent<Self>, T>(&mut self, use_group: impl for<'f> FnOnce(&'f mut G::Facet<'f>) -> T) -> Option<T> {
        G::lend(self, use_group)
    }
}

// expansion/host/group_lending.rs
impl<'h, 's> Lent<MacroHost<'h, 's>> for dyn Warnings {
    fn lend<T>(host: &mut MacroHost<'h, 's>, use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T) -> Option<T> {
        Some(use_group(&mut WarningsFacet::new(&mut host.expansion.reports.problems)))
    }
}

// src/lint/rule_host.rs: a group the lint does not grant
impl Lent<RuleHost<'_>> for dyn ModuleQueries {}
```

`HostGroup`'s facet type carries the borrow's lifetime: `dyn Warnings` alone is `dyn Warnings + 'static`, and a facet that borrows the host is not `'static`. A built-in asks with `host.granted::<dyn Warnings, _>(|group| operations.warning.report(group))?`; `BuiltinHost::granted` turns `None` into today's refusal, which names the built-in. The 25 call sites of `granted` in `interpret/builtins/mod.rs` change that way in h01.

The eight bounds `dyn G: Lent<H>` are stated once. The built-in table becomes `BuiltinTable<H>`, whose rows are an associated constant of one impl bounded by the seven groups the built-ins use; one blanket impl gives every host the two calls the interpreter makes:

```rust
// interpret/host_dispatch.rs
pub trait HostDispatch {
    fn run_builtin(&mut self, call: BuiltinCall<'_>) -> Result<Value, Diagnostic>;
    fn read_global(&mut self, binding: BindingId, span: Span) -> Result<Value, Diagnostic>;
}

impl<H: Host> HostDispatch for H
where
    BuiltinTable<H>: BuiltinRows<H>,
    dyn GlobalValues: Lent<H>,
{ /* ... */ }
```

`Interpreter<'h, H: HostDispatch>` holds `&'h mut H`, so the interpreter is compiled once per host: `MacroHost`, `RuleHost`, and `PartialHost` in tests. Holding `&mut dyn HostDispatch` instead keeps one copy; branch `measure-rm-3f56` builds both into today's code, with `Expander` lending itself as h01 does, and section 12 gives the counts. The prototype writes the closure as `impl FnOnce(&mut Self::Facet<'_>)`, which elides to the same higher-ranked bound; the branch spells it out. The generic interpreter runs 4.5% fewer instructions on `macro_heavy` than main and the `dyn` one 3.6% more, so the design takes the generic one.

| Host | Methods today (non-private) | After h01 and h02 (non-private) |
| --- | ---: | ---: |
| `MacroHost` (round 6) | 9 (9) | 4 (4): `new`, `lend`, `run_builtin`, `read_global` |
| `RuleHost` | 23 (21): 7 inherent, `Host`'s 8, its four facets' 8 | 18 (16): 7 inherent, 3, the same facets' 8 |
| `PartialHost` (test) | 12 | 7 |
| `Expander` until h02 | 32 trait functions | 27: 3 plus the 24 facet functions it implements until h02 |

`RuleHost` implements its four facets itself, as today, and grants exactly the groups it grants today: global values, name comparison, source queries and warnings. Its 16 non-private methods are today's 21 less five, still over 7 when trait methods count; it implements its four facets itself, as today, and section 13 asks whether a lint-side item should split it. Lint rules are unchanged.

`MacroHost` holds `&mut Expansion` and nothing else. Six facets read the state without recursing and live in `views/facets/`; `GlobalValuesFacet` and `ExpansionCallbacksFacet` hold `&mut Expansion` and ask `EvaluatedGlobal`, `ModuleLoading`, `TrialExpansion` and `NameResolution`, so they live in `expansion/host/`, with the eight `Lent<MacroHost>` impls of `GroupLending`.
