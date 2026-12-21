### 4.11 The prototype

Branch `prototype-rm-3f56`, folder `prototypes/expansion-7/`: round 6's standalone crate (its own `[workspace]`) with this round's changes. `cargo test` runs 19 tests, `cargo clippy --all-targets` is clean under the repository's `clippy.toml`, and its file-graph check (`deps.py`) finds no file cycle and no sibling-folder cycle. Beyond what round 6 compiled, it compiles:

- the host of section 4.6: `HostGroup`, `Lent<H>` with a provided refusing `lend`, `Host` with one provided method, and `HostDispatch` with one blanket impl that states the bounds once; `MacroHost` lending stack facets in `expansion/host/group_lending.rs`; `RuleHost` granting warnings and refusing the other groups with empty impls; `PartialHost` deciding at run time; the interpreter run over each, generic and through `&mut dyn HostDispatch`, and a refusal that names the built-in;
- `Expansion` with private fields, read only inside `expansion/`, and the roots reaching state through `Source<T>`, `into_groups` and `reading`;
- a migration holder, `FieldBoundForm` over `&mut Expansion`, that asks a moved view (`NameResolution`) and calls an unmoved method through `Expander::over`, and a test that reads state through `Source<T>` in place of a field.

Round 6's recursions (section 4.7) still run through the new host. The holder is `#[cfg(test)]` in the prototype, because no prototype path builds it. Branch `measure-rm-3f56` (`3de567973`, `37ecaf446`) builds h01's shape into today's interpreter, lint and `Expander`, with `Expander` lending itself and no stack facets, which come in h02: it passes the 126 `interpret` unit tests, the 99 `lint` unit tests and clippy, and `impl Lent<RuleHost<'_>> for dyn Warnings` compiles across the crate boundary.
