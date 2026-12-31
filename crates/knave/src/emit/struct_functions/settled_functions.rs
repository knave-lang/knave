use rustc_hash::FxHashMap;

use super::assemblies::Assemblies;
use super::assembly::Assembly;
use super::untyped_locals::UntypedLocals;
use crate::core::BindingId;
use crate::emit::unnamed_type::UnnamedType;
use crate::types::{SchemeBindings, TailCalls, Type, TypeVar, TypedExpr, TypedExprKind};

pub(super) struct SettledFunctions<'a> {
    assemblies: Assemblies<'a>,
    definition: BindingId,
    types: FxHashMap<TypeVar, Type>,
}

impl<'a> SettledFunctions<'a> {
    pub(super) fn within(assemblies: Assemblies<'a>, definition: BindingId) -> Self {
        Self {
            assemblies,
            definition,
            types: FxHashMap::default(),
        }
    }

    pub(super) fn in_type(&self, expected: &Type) -> Type {
        match expected {
            Type::Var(stand_in) => (self.types.get(stand_in)).unwrap_or(expected).clone(),
            _ => expected.map_parts(|part| self.in_type(part)),
        }
    }

    pub(super) fn settle_inside(
        &mut self,
        result: &TypedExpr,
        expected: &Type,
        locals: &UntypedLocals<'_>,
    ) {
        if !matches!(expected, Type::Var(_)) {
            self.settle(result, expected, locals);
        }
    }

    fn settle(&mut self, value: &TypedExpr, expected: &Type, locals: &UntypedLocals<'_>) {
        if let Some(assembly) = self.assemblies.of(value) {
            if !self.is_next_iteration(value) {
                self.settle_assembly(&assembly, expected, locals);
            }
        } else if Self::has_own_type(value, locals) {
            self.bind(expected, &value.ty);
        }
    }

    fn is_next_iteration(&self, value: &TypedExpr) -> bool {
        TailCalls::recurrence(Some(self.definition), value).is_some()
    }

    fn settle_assembly(
        &mut self,
        assembly: &Assembly<'_>,
        expected: &Type,
        locals: &UntypedLocals<'_>,
    ) {
        self.bind(expected, &assembly.result);
        let given = SchemeBindings::generics_bound_by(&assembly.result, expected);
        for (declared, part) in &assembly.parts {
            self.settle(part, &declared.substitute(&given), locals);
        }
    }

    fn has_own_type(value: &TypedExpr, locals: &UntypedLocals<'_>) -> bool {
        match value.kind {
            TypedExprKind::Fn(_) => true,
            _ => UntypedLocals::root_of(value).is_some() && locals.gives_type(value),
        }
    }

    fn bind(&mut self, expected: &Type, given: &Type) {
        match (expected, given) {
            (Type::Var(stand_in), Type::Function(..)) if !UnnamedType::is_placeholder(expected) => {
                self.types.insert(*stand_in, given.clone());
            }
            _ => (expected.parts().into_iter().zip(given.parts()))
                .for_each(|(expected, given)| self.bind(expected, given)),
        }
    }
}
