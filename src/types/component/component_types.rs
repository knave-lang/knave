use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) struct ComponentTypes {
    members: FxHashMap<BindingId, Type>,
    monomorphic: Vec<Type>,
}

impl ComponentTypes {
    pub(in crate::types) fn expect(&mut self, member: BindingId, ty: Type) {
        self.members.insert(member, ty);
    }

    pub(in crate::types) fn expected(&self, member: BindingId) -> &Type {
        &self.members[&member]
    }

    pub(in crate::types) fn expected_if_member(&self, binding: BindingId) -> Option<&Type> {
        self.members.get(&binding)
    }

    pub(in crate::types) fn bodies(&self) -> impl Iterator<Item = &Type> {
        self.members.values()
    }

    pub(in crate::types) fn clear(&mut self) {
        self.members.clear();
    }

    pub(in crate::types) fn hold_monomorphic(&mut self, ty: Type) {
        self.monomorphic.push(ty);
    }

    pub(in crate::types) fn monomorphic(&self) -> &[Type] {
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
