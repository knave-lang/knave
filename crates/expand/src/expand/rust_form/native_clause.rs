use super::native_clause_problems::NativeClauseProblems;
use crate::core::Native;
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::shape::{Shape, WordClause, WordClauses};
use crate::modules::{ModuleRegistry, ModuleSources};
use crate::reader::{Form, Symbol};

pub(super) struct NativeClause<'c> {
    shape: &'c Shape<'c>,
    modules: &'c ModuleRegistry,
}

impl<'c> NativeClause<'c> {
    pub(super) fn new(shape: &'c Shape<'c>, modules: &'c ModuleRegistry) -> Self {
        Self { shape, modules }
    }

    pub(super) fn split(&self, items: &[Form]) -> Result<(Option<Native>, Vec<Form>), Diagnostic> {
        let clauses = WordClauses::read(items, Native::CLAUSE, Expander::RUST_PARTS);
        let native = self.named_by(clauses.written())?;
        Ok((native, clauses.into_kept()))
    }

    fn named_by(&self, written: &[WordClause<'_>]) -> Result<Option<Native>, Diagnostic> {
        self.reject_outside_the_prelude(written)?;
        match written {
            [] => Ok(None),
            [clause] => Ok(Some(Native::named(clause.word()))),
            [_, repeated, ..] => Err(NativeClauseProblems::repeated(self.shape, repeated)),
        }
    }

    fn reject_outside_the_prelude(&self, written: &[WordClause<'_>]) -> Result<(), Diagnostic> {
        written
            .iter()
            .find(|clause| !self.is_written_in_the_prelude(clause.head()))
            .map_or(Ok(()), |clause| {
                Err(NativeClauseProblems::outside_the_prelude(clause))
            })
    }

    fn is_written_in_the_prelude(&self, head: &Symbol) -> bool {
        self.modules.records().any(|module| {
            head.scopes().contains(module.scopes().base())
                && ModuleSources::is_embedded_prelude(module.path())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::core::ModulePath;
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::ModuleSources;
    use crate::source::SourceMap;

    struct EmbeddedModuleFixture;

    impl EmbeddedModuleFixture {
        const MODULE: &str = "prelude/pair";

        fn codes_of(source: &str) -> Vec<DiagnosticCode> {
            let mut sources = SourceMap::default();
            let entry = sources.add(Self::MODULE, source);
            let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
            Expander::new(&mut sources, module_sources, &FixtureRuntime)
                .expand(ModulePath::new(Self::MODULE), entry)
                .err()
                .iter()
                .flat_map(|errors| errors.in_source_order())
                .filter_map(|error| error.code().cloned())
                .collect()
        }
    }

    #[test]
    fn a_prelude_template_names_one_native() {
        let codes = EmbeddedModuleFixture::codes_of(
            "(def twice (rust \"{0} * 2\" (fn (i64) i64) (native twice)))",
        );
        assert_eq!(codes, []);
    }

    #[test]
    fn a_prelude_template_cannot_name_two_natives() {
        let codes = EmbeddedModuleFixture::codes_of(
            "(def twice (rust \"{0} * 2\" (fn (i64) i64) (native twice) (native double)))",
        );
        assert_eq!(codes, [DiagnosticCode::MALFORMED_FORM]);
    }
}
