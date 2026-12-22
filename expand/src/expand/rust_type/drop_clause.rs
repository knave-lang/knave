use super::drop_clause_problems::DropClauseProblems;
use crate::core::{ModuleId, RustDrop};
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::modules::{ModuleRegistry, ModuleSources};
use crate::reader::Form;
use crate::source::Span;

#[derive(Default)]
pub(super) struct DropClause {
    stated: RustDrop,
    span: Option<Span>,
}

impl DropClause {
    pub(super) fn split(
        shape: &Shape<'_>,
        items: &[Form],
        parts: usize,
    ) -> Result<(Self, Vec<Form>), Diagnostic> {
        let mut clause = Self::default();
        let mut kept = Vec::with_capacity(items.len());
        for (position, item) in items.iter().enumerate() {
            match Self::word(item).filter(|_| position >= parts) {
                Some(word) => clause = Self::named(shape, item, word)?,
                None => kept.push(item.clone()),
            }
        }
        Ok((clause, kept))
    }

    pub(super) fn stated_in(
        self,
        module: Option<ModuleId>,
        modules: &ModuleRegistry,
    ) -> Result<RustDrop, Diagnostic> {
        let in_prelude =
            module.is_some_and(|module| ModuleSources::is_prelude(modules.get(module).path()));
        match self.span {
            Some(span) if !in_prelude => Err(DropClauseProblems::outside_the_prelude(span)),
            _ => Ok(self.stated),
        }
    }

    fn word(clause: &Form) -> Option<&str> {
        let [head, word] = clause.as_list()? else {
            return None;
        };
        let head = head.as_symbol()?;
        (head.name() == RustDrop::CLAUSE).then_some(word.as_symbol()?.name())
    }

    fn named(shape: &Shape<'_>, clause: &Form, word: &str) -> Result<Self, Diagnostic> {
        let stated =
            RustDrop::named(word).ok_or_else(|| DropClauseProblems::unknown_word(shape, clause))?;
        Ok(Self {
            stated,
            span: Some(clause.span()),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::core::{CorePrinter, ModulePath};
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::Expander;
    use crate::modules::ModuleSources;
    use crate::source::SourceMap;

    struct DropClauseFixture {
        module: &'static str,
        source: &'static str,
    }

    impl DropClauseFixture {
        const PRELUDE_MODULE: &str = "prelude/fixture";
        const PROGRAM_MODULE: &str = "fixture";

        fn in_the_prelude(source: &'static str) -> Self {
            Self {
                module: Self::PRELUDE_MODULE,
                source,
            }
        }

        fn in_a_program(source: &'static str) -> Self {
            Self {
                module: Self::PROGRAM_MODULE,
                source,
            }
        }

        fn printed(&self) -> Result<String, Vec<DiagnosticCode>> {
            let mut sources = SourceMap::default();
            let entry = sources.add(self.module, self.source);
            let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
            let program = Expander::new(&mut sources, module_sources)
                .expand(ModulePath::new(self.module), entry)
                .map_err(|errors| {
                    (errors.in_source_order().into_iter())
                        .filter_map(|error| error.code().cloned())
                        .collect::<Vec<_>>()
                })?;
            Ok(CorePrinter::new(&program.bindings).module(program.entry_module()))
        }
    }

    #[test]
    fn a_prelude_rust_type_prints_its_drop_clause() {
        let fixture = DropClauseFixture::in_the_prelude(
            "(rust-type (row item) \"Vec<{0}>\" (drop none) (format debug))",
        );
        assert_eq!(
            fixture.printed().as_deref(),
            Ok("(rust-type (row item) \"Vec<{0}>\" (format debug) (drop none))\n")
        );
    }

    #[test]
    fn a_prelude_enum_prints_its_drop_clause() {
        let source = "(enum (maybe item) (rust \"Option\" bare (drop none)) (some item) none)";
        let fixture = DropClauseFixture::in_the_prelude(source);
        assert_eq!(fixture.printed(), Ok(format!("{source}\n")));
    }

    #[test]
    fn a_program_cannot_state_a_drop() {
        let fixture =
            DropClauseFixture::in_a_program("(rust-type file \"std::fs::File\" (drop none))");
        assert_eq!(
            fixture.printed(),
            Err(vec![DiagnosticCode::DROP_CLAUSE_OUTSIDE_PRELUDE])
        );
    }

    #[test]
    fn a_program_enum_without_the_clause_prints_none() {
        let source = "(enum shape (rust \"Shape\") round)";
        let fixture = DropClauseFixture::in_a_program(source);
        assert_eq!(fixture.printed(), Ok(format!("{source}\n")));
    }

    #[test]
    fn a_type_head_that_reads_like_the_clause_stays_the_head() {
        let source = "(rust-type (drop none) \"Vec<{0}>\")";
        let fixture = DropClauseFixture::in_a_program(source);
        assert_eq!(fixture.printed(), Ok(format!("{source}\n")));
    }
}
