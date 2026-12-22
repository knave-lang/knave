use crate::core::PrintFormat;
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct PrintFormatClause;

impl PrintFormatClause {
    const HELP: &'static str = "the one format a `rust-type` names is `(format debug)`";

    pub(super) fn split(
        shape: &Shape<'_>,
        parts: usize,
    ) -> Result<(PrintFormat, Vec<Form>), Diagnostic> {
        let items = shape.at_least(parts)?;
        let mut format = PrintFormat::default();
        let mut kept = items[..parts].to_vec();
        for item in &items[parts..] {
            match Self::word(item) {
                Some(word) => format = Self::named(shape, item, word)?,
                None => kept.push(item.clone()),
            }
        }
        Ok((format, kept))
    }

    fn word(clause: &Form) -> Option<&str> {
        let [head, word] = clause.as_list()? else {
            return None;
        };
        let head = head.as_symbol()?;
        (head.name() == PrintFormat::CLAUSE).then_some(word.as_symbol()?.name())
    }

    fn named(shape: &Shape<'_>, clause: &Form, word: &str) -> Result<PrintFormat, Diagnostic> {
        PrintFormat::named(word).ok_or_else(|| shape.malformed_with_help(clause, Self::HELP))
    }
}
