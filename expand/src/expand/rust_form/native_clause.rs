use super::native_clause_problems::NativeClauseProblems;
use super::word_clause::WordClause;
use crate::core::Native;
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::modules::{ModuleRegistry, ModuleSources};
use crate::reader::{Form, Symbol};

pub(super) struct NativeClause<'f> {
    written: Option<WordClause<'f>>,
}

impl<'f> NativeClause<'f> {
    pub(super) fn split(
        shape: &Shape<'_>,
        clauses: &'f [Form],
    ) -> Result<(Self, Vec<&'f Form>), Diagnostic> {
        let mut native = Self { written: None };
        let mut kept = Vec::new();
        for clause in clauses {
            match WordClause::read(clause, Native::CLAUSE) {
                Some(_) if native.written.is_some() => {
                    return Err(NativeClauseProblems::repeated(shape, clause));
                }
                Some(written) => native.written = Some(written),
                None => kept.push(clause),
            }
        }
        Ok((native, kept))
    }

    pub(super) fn named_in(self, modules: &ModuleRegistry) -> Result<Option<Native>, Diagnostic> {
        match self.written {
            Some(clause) if !Self::is_written_in_the_prelude(clause.head(), modules) => {
                Err(NativeClauseProblems::outside_the_prelude(&clause))
            }
            written => Ok(written.map(|clause| Native::named(clause.word()))),
        }
    }

    fn is_written_in_the_prelude(head: &Symbol, modules: &ModuleRegistry) -> bool {
        modules.records().any(|module| {
            head.scopes().contains(module.scopes().base())
                && ModuleSources::is_embedded_prelude(module.path())
        })
    }
}
