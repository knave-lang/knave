use rustc_hash::FxHashSet;

use super::region_rules::RegionRules;
use super::user_rust::UserRust;
use crate::core::BindingId;
use crate::types::{ChangedArgument, PassedCall, Pipelines, Type};

pub(super) struct StoringTypes<'r> {
    rules: &'r dyn RegionRules,
}

impl<'r> StoringTypes<'r> {
    pub(super) fn new(rules: &'r dyn RegionRules) -> Self {
        Self { rules }
    }

    pub(super) fn include(&self, ty: &Type) -> bool {
        self.may_keep_a_borrow(ty)
            && self.any_part(ty, &mut FxHashSet::default(), &|part| {
                self.is_mutable_store(part) || self.is_user_rust(part)
            })
    }

    pub(super) fn include_user_rust(&self, ty: &Type) -> bool {
        self.may_keep_a_borrow(ty)
            && self.any_part(ty, &mut FxHashSet::default(), &|part| {
                self.is_user_rust(part)
            })
    }

    pub(super) fn may_keep_a_borrow(&self, ty: &Type) -> bool {
        self.rules.carries_borrow(ty) || self.pipelines().may_hold_a_closure(ty)
    }

    pub(super) fn may_hold_a_trait_object(&self, ty: &Type) -> bool {
        self.any_part(ty, &mut FxHashSet::default(), &|part| {
            matches!(part, Type::TraitObject(_))
        })
    }

    pub(super) fn may_receive_a_borrow(&self, target: usize, call: &PassedCall) -> bool {
        let is_store = (call.arguments.get(target))
            .and_then(ChangedArgument::of)
            .is_some_and(|changed| self.may_keep_a_borrow(changed.ty()));
        is_store
            && (call.arguments.iter().enumerate()).any(|(position, argument)| {
                position != target && self.may_keep_a_borrow(&argument.value.ty)
            })
    }

    fn is_mutable_store(&self, ty: &Type) -> bool {
        matches!(ty, Type::Mut(_, target)
            if self.may_keep_a_borrow(target))
    }

    fn is_user_rust(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _)
            if UserRust::of(self.rules.program()).names_type(*binding))
    }

    fn any_part(
        &self,
        ty: &Type,
        visited: &mut FxHashSet<BindingId>,
        is_sought: &dyn Fn(&Type) -> bool,
    ) -> bool {
        if matches!(ty, Type::Function(..)) {
            return false;
        }
        is_sought(ty)
            || (ty
                .parts()
                .into_iter()
                .chain(self.declared_parts(ty, visited)))
            .any(|part| self.any_part(part, visited, is_sought))
    }

    fn declared_parts(&self, ty: &Type, visited: &mut FxHashSet<BindingId>) -> Vec<&'r Type> {
        let Type::Named(binding, _) = ty else {
            return Vec::new();
        };
        if !visited.insert(*binding) {
            return Vec::new();
        }
        let types = self.rules.program().declarations.types();
        let fields = types.structs().get(*binding).into_iter();
        let payloads = types.enums().get(*binding).into_iter();
        (fields.flat_map(|definition| definition.fields.iter().map(|(_, field)| field)))
            .chain(payloads.flat_map(|definition| definition.payload_types()))
            .collect()
    }

    fn pipelines(&self) -> Pipelines<'r> {
        Pipelines::new(self.rules.program().declarations.types().rust_types())
    }
}
