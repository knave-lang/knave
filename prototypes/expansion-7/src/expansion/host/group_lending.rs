use super::MacroHost;
use super::expansion_callbacks_facet::ExpansionCallbacksFacet;
use super::global_values_facet::GlobalValuesFacet;
use crate::interpret::{ExpansionCallbacks, GlobalValues, Lent, Warnings};
use crate::views::WarningsFacet;

impl<'h, 's> Lent<MacroHost<'h, 's>> for dyn GlobalValues {
    fn lend<T>(
        host: &mut MacroHost<'h, 's>,
        use_group: impl FnOnce(&mut Self::Facet<'_>) -> T,
    ) -> Option<T> {
        Some(use_group(&mut GlobalValuesFacet::new(host.expansion)))
    }
}

impl<'h, 's> Lent<MacroHost<'h, 's>> for dyn ExpansionCallbacks {
    fn lend<T>(
        host: &mut MacroHost<'h, 's>,
        use_group: impl FnOnce(&mut Self::Facet<'_>) -> T,
    ) -> Option<T> {
        Some(use_group(&mut ExpansionCallbacksFacet::new(host.expansion)))
    }
}

impl<'h, 's> Lent<MacroHost<'h, 's>> for dyn Warnings {
    fn lend<T>(
        host: &mut MacroHost<'h, 's>,
        use_group: impl FnOnce(&mut Self::Facet<'_>) -> T,
    ) -> Option<T> {
        Some(use_group(&mut WarningsFacet::new(
            &mut host.expansion.reports.problems,
        )))
    }
}
