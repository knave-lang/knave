use rustc_hash::FxHashSet;

use crate::core::BindingId;

#[derive(Default)]
pub(in crate::types) struct DefinitionOrder {
    unchecked: FxHashSet<BindingId>,
    entry_function: Option<BindingId>,
    recursive_group: Vec<BindingId>,
}

impl DefinitionOrder {
    pub(in crate::types) fn new(
        unchecked: FxHashSet<BindingId>,
        entry_function: Option<BindingId>,
    ) -> Self {
        Self {
            unchecked,
            entry_function,
            recursive_group: Vec::new(),
        }
    }

    pub(in crate::types) fn is_unchecked(&self, binding: BindingId) -> bool {
        self.unchecked.contains(&binding)
    }

    pub(in crate::types) fn is_entry(&self, binding: BindingId) -> bool {
        self.entry_function == Some(binding)
    }

    pub(in crate::types) fn open_component(
        &mut self,
        members: impl IntoIterator<Item = BindingId>,
    ) {
        self.recursive_group = members.into_iter().collect();
    }

    pub(in crate::types) fn close_component(&mut self) {
        self.recursive_group.clear();
    }

    pub(in crate::types) fn recursive_group(&self) -> &[BindingId] {
        &self.recursive_group
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::DefinitionOrder;
    use crate::core::BindingId;

    const ENTRY: BindingId = BindingId::from_index(0);
    const HELPER: BindingId = BindingId::from_index(1);

    #[test]
    fn only_the_entry_function_is_the_entry() {
        let order = DefinitionOrder::new(FxHashSet::default(), Some(ENTRY));
        assert!(order.is_entry(ENTRY));
        assert!(!order.is_entry(HELPER));
    }

    #[test]
    fn only_a_definition_left_out_of_checking_is_unchecked() {
        let order = DefinitionOrder::new(FxHashSet::from_iter([HELPER]), Some(ENTRY));
        assert!(order.is_unchecked(HELPER));
        assert!(!order.is_unchecked(ENTRY));
    }

    #[test]
    fn a_component_is_the_recursive_group_until_it_closes() {
        let mut order = DefinitionOrder::default();
        order.open_component([HELPER, ENTRY]);
        assert_eq!(order.recursive_group(), [HELPER, ENTRY]);
        order.close_component();
        assert!(order.recursive_group().is_empty());
    }
}
