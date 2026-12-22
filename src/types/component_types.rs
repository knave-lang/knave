use rustc_hash::FxHashMap;

use super::ty::Type;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct ComponentTypes {
    members: FxHashMap<BindingId, Type>,
    monomorphic: Vec<Type>,
}

impl ComponentTypes {
    pub(super) fn expect(&mut self, member: BindingId, ty: Type) {
        self.members.insert(member, ty);
    }

    pub(super) fn expected(&self, member: BindingId) -> &Type {
        &self.members[&member]
    }

    pub(super) fn expected_if_member(&self, binding: BindingId) -> Option<&Type> {
        self.members.get(&binding)
    }

    pub(super) fn bodies(&self) -> impl Iterator<Item = &Type> {
        self.members.values()
    }

    pub(super) fn clear(&mut self) {
        self.members.clear();
    }

    pub(super) fn hold_monomorphic(&mut self, ty: Type) {
        self.monomorphic.push(ty);
    }

    pub(super) fn monomorphic(&self) -> &[Type] {
        &self.monomorphic
    }
}

#[cfg(test)]
mod tests {
    use super::ComponentTypes;
    use crate::core::BindingId;
    use crate::types::ty::Type;

    const MEMBER: BindingId = BindingId::from_index(0);

    #[test]
    fn a_member_has_its_expected_type_until_the_component_clears() {
        let mut component = ComponentTypes::default();
        component.expect(MEMBER, Type::unit());
        assert_eq!(component.expected(MEMBER), &Type::unit());
        assert_eq!(component.expected_if_member(MEMBER), Some(&Type::unit()));
        component.clear();
        assert_eq!(component.expected_if_member(MEMBER), None);
        assert_eq!(component.bodies().count(), 0);
    }

    #[test]
    fn a_monomorphic_type_outlives_its_component() {
        let mut component = ComponentTypes::default();
        component.hold_monomorphic(Type::unit());
        component.clear();
        assert_eq!(component.monomorphic(), [Type::unit()]);
    }
}
