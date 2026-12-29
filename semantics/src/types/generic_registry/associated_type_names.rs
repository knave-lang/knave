use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::types::ty::GenericId;

#[derive(Default)]
pub struct AssociatedTypeNames {
    names: FxHashMap<GenericId, Rc<str>>,
}

impl AssociatedTypeNames {
    pub(in crate::types) fn record(&mut self, generic: GenericId, name: Rc<str>) {
        self.names.insert(generic, name);
    }

    pub fn include(&self, generic: GenericId) -> bool {
        self.names.contains_key(&generic)
    }

    pub fn name_of(&self, generic: GenericId) -> Option<&Rc<str>> {
        self.names.get(&generic)
    }
}

#[cfg(test)]
mod tests {
    use super::AssociatedTypeNames;
    use crate::types::ty::GenericId;

    #[test]
    fn a_recorded_generic_reads_back_its_name() {
        let [item, other] = [0, 1].map(GenericId::new);
        let mut names = AssociatedTypeNames::default();
        names.record(item, "item".into());
        assert_eq!(names.name_of(item).map(|name| &**name), Some("item"));
        assert!(names.include(item));
        assert!(!names.include(other));
    }
}
