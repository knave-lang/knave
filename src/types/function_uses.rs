use super::instantiation_target::InstantiationTarget;
use super::ty::{GenericId, Type};
use super::use_kind::UseKind;
use super::use_site::UseSite;
use super::use_types::UseTypes;
use crate::core::BindingId;

pub type SitedUse = (BindingId, Option<Type>);

pub(super) struct FunctionUses {
    target: InstantiationTarget,
    sites: Vec<UseSite>,
    uses: Vec<UseTypes>,
}

impl FunctionUses {
    pub(super) fn new(target: InstantiationTarget, sites: Vec<UseSite>) -> Self {
        Self {
            target,
            sites,
            uses: Vec::new(),
        }
    }

    pub(super) fn target(&self) -> &InstantiationTarget {
        &self.target
    }

    pub(super) fn is_unused(&self) -> bool {
        self.sites.is_empty()
    }

    pub(super) fn resolve(
        &mut self,
        types_at: impl Fn(&UseSite, &InstantiationTarget) -> UseTypes,
    ) {
        self.uses = (self.sites.iter())
            .map(|site| types_at(site, &self.target))
            .collect();
    }

    pub(super) fn uses_of(&self, generic: GenericId) -> impl Iterator<Item = (UseKind, &UseTypes)> {
        self.sited(generic)
            .zip(&self.uses)
            .map(|(site, used)| (site.kind, used))
    }

    pub(super) fn sited_uses(&self, generic: GenericId) -> Vec<SitedUse> {
        self.sited(generic)
            .zip(&self.uses)
            .map(|(site, used)| (site.enclosing, used.given_to(generic).cloned()))
            .collect()
    }

    pub(super) fn passed_types(&self, generic: GenericId) -> Vec<SitedUse> {
        let passed = |site: &UseSite| {
            let types = self.target.types_given(&site.actual);
            (site.enclosing, types.given_to(generic).cloned())
        };
        self.sited(generic).map(passed).collect()
    }

    fn sited(&self, generic: GenericId) -> impl Iterator<Item = &UseSite> {
        let is_param = self.target.params().contains(&generic);
        self.sites.iter().filter(move |_| is_param)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::PrimitiveType;
    use crate::types::function_uses_fixture::FunctionUsesFixture;
    use crate::types::{GenericId, Type};

    #[test]
    fn a_called_function_is_not_unused() {
        let uses = FunctionUsesFixture::new().called_with(Type::Primitive(PrimitiveType::U8));
        assert!(!uses.is_unused());
    }

    #[test]
    fn a_function_without_calls_is_unused() {
        assert!(FunctionUsesFixture::new().called_with_each([]).is_unused());
    }

    #[test]
    fn a_type_parameter_of_another_function_has_no_uses() {
        let uses = FunctionUsesFixture::new().called_with(Type::Primitive(PrimitiveType::U8));
        let of_another_function = GenericId::new(1);
        assert!(uses.sited_uses(of_another_function).is_empty());
    }
}
