use super::word_clauses::WordClauses;
use crate::core::PrintFormat;
use crate::diagnostic::Diagnostic;
use crate::expand::rust_form::WordClause;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct PrintFormatClause;

impl PrintFormatClause {
    pub(super) fn split(
        shape: &Shape<'_>,
        parts: usize,
    ) -> Result<(PrintFormat, Vec<Form>), Diagnostic> {
        let items = shape.at_least(parts)?;
        let clauses = WordClauses::read(items, PrintFormat::CLAUSE, parts);
        let mut format = PrintFormat::default();
        for written in clauses.written() {
            format = Self::stated_by(shape, written)?;
        }
        Ok((format, clauses.into_kept()))
    }

    fn stated_by(shape: &Shape<'_>, clause: &WordClause<'_>) -> Result<PrintFormat, Diagnostic> {
        PrintFormat::named(clause.word())
            .ok_or_else(|| shape.malformed_with_help(clause.form(), Self::one_format_help(shape)))
    }

    fn one_format_help(shape: &Shape<'_>) -> String {
        format!(
            "the one format a `{}` names is `(format debug)`",
            shape.written_name()
        )
    }
}
