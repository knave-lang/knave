use super::drop_clause::DropClause;
use super::print_format_clause::PrintFormatClause;
use crate::core::{ModuleId, PrintFormat, RustDrop};
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::modules::ModuleRegistry;
use crate::reader::Form;

pub(super) struct StatedClauses {
    pub(super) format: PrintFormat,
    pub(super) drop: RustDrop,
    pub(super) items: Vec<Form>,
}

impl StatedClauses {
    pub(super) const RUST_TYPE_PARTS: usize = 3;

    pub(super) fn split(
        shape: &Shape<'_>,
        module: Option<ModuleId>,
        modules: &ModuleRegistry,
    ) -> Result<Self, Diagnostic> {
        let (format, items) = PrintFormatClause::split(shape, Self::RUST_TYPE_PARTS)?;
        let (drop, items) = DropClause::split(shape, &items, Self::RUST_TYPE_PARTS)?;
        let drop = drop.stated_in(module, modules)?;
        Ok(Self {
            format,
            drop,
            items,
        })
    }
}
