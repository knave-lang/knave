use super::{
    DefinitionQueries, ExpansionCallbacks, GlobalValues, Host, Lent, ModuleNotes, ModuleQueries,
    NameComparison, SourceQueries, Value, Warnings,
};
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct PartialHost {
    offers_groups: bool,
}

impl PartialHost {
    pub(super) fn offering_nothing() -> Self {
        Self {
            offers_groups: false,
        }
    }

    pub(super) fn offering_its_groups() -> Self {
        Self {
            offers_groups: true,
        }
    }
}

impl GlobalValues for PartialHost {
    fn global_value(&mut self, _binding: BindingId, _span: Span) -> Result<Value, Diagnostic> {
        Ok(Value::Bool(true))
    }
}

impl Warnings for PartialHost {
    fn report_warning(&mut self, _warning: Diagnostic) {}
}

impl Host for PartialHost {}

impl Lent<PartialHost> for dyn GlobalValues {
    fn lend<T>(
        host: &mut PartialHost,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        host.offers_groups.then(|| use_group(host))
    }
}

impl Lent<PartialHost> for dyn Warnings {
    fn lend<T>(
        host: &mut PartialHost,
        use_group: impl for<'f> FnOnce(&'f mut Self::Facet<'f>) -> T,
    ) -> Option<T> {
        host.offers_groups.then(|| use_group(host))
    }
}

impl Lent<PartialHost> for dyn ModuleQueries {}

impl Lent<PartialHost> for dyn DefinitionQueries {}

impl Lent<PartialHost> for dyn ModuleNotes {}

impl Lent<PartialHost> for dyn NameComparison {}

impl Lent<PartialHost> for dyn ExpansionCallbacks {}

impl Lent<PartialHost> for dyn SourceQueries {}
