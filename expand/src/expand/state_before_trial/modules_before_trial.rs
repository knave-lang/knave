use crate::expand::Expander;
use crate::modules::RegistryMark;

pub(super) struct ModulesBeforeTrial {
    registered: RegistryMark,
    expanded: usize,
}

impl ModulesBeforeTrial {
    pub(super) fn of(expander: &Expander<'_>) -> Self {
        Self {
            registered: RegistryMark::of(&expander.modules),
            expanded: expander.tables.order.len(),
        }
    }

    pub(super) fn restore(self, expander: &mut Expander<'_>) {
        self.registered.restore(&mut expander.modules);
        for module in expander.tables.order.split_off(self.expanded) {
            expander.tables.expanded.remove(&module);
        }
    }
}
