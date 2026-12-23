use std::cell::RefCell;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    PassedCall, Type, TypeLifetimes, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
    TypedStructExpr,
};

pub struct SharedLifetimes<'p> {
    program: &'p TypedProgram,
    known: RefCell<FxHashMap<BindingId, bool>>,
}

impl<'p> SharedLifetimes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            known: RefCell::default(),
        }
    }

    pub fn span_the_layers_of(&self, value: &TypedExpr, ties: &ResultTies<'_>) -> bool {
        match &value.kind {
            _ if let Some(PassedCall { callee, .. }) = PassedCall::of(value) => ties
                .called_function(callee)
                .is_some_and(|(definition, _)| self.span_the_result_of(definition)),
            TypedExprKind::Struct(TypedStructExpr::New(..)) | TypedExprKind::Variant(..) => {
                matches!(&value.ty, Type::Named(declared, _) if self.span_declared(*declared))
            }
            _ => false,
        }
    }

    fn span_the_result_of(&self, function: &TypedDefinition) -> bool {
        self.remembered(function.binding, || match &function.value.ty {
            Type::Function(_, _, result) => self.span(&[result.as_ref()]),
            _ => false,
        })
    }

    fn span_declared(&self, declared: BindingId) -> bool {
        self.remembered(declared, || self.span(&self.stored_types(declared)))
    }

    fn span(&self, types: &[&Type]) -> bool {
        let writes_lifetimes = types.iter().any(|ty| TypeLifetimes::of(ty).names_written());
        let mut visiting = FxHashSet::default();
        types.iter().any(|ty| {
            if writes_lifetimes {
                self.nest_as_written_in(ty)
            } else {
                self.nest_in(ty, &mut visiting)
            }
        })
    }

    fn nest_as_written_in(&self, ty: &Type) -> bool {
        let nests_here = match ty {
            Type::Ref(lifetime, referent) | Type::Mut(lifetime, referent) => {
                TypeLifetimes::of(referent).all().contains(lifetime) || self.hide_in(referent)
            }
            Type::Named(declared, _) => {
                self.nest_in_declaration(*declared, &mut FxHashSet::default())
            }
            _ => false,
        };
        nests_here
            || ty
                .parts()
                .into_iter()
                .any(|part| self.nest_as_written_in(part))
    }

    fn hide_in(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(declared, _) if self.program.definition_holds_borrow(*declared))
            || ty.parts().into_iter().any(|part| self.hide_in(part))
    }

    fn remembered(&self, binding: BindingId, decide: impl FnOnce() -> bool) -> bool {
        if let Some(known) = self.known.borrow().get(&binding) {
            return *known;
        }
        let decided = decide();
        self.known.borrow_mut().insert(binding, decided);
        decided
    }

    fn nest_in(&self, ty: &Type, visiting: &mut FxHashSet<BindingId>) -> bool {
        match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                self.program.type_holds_borrow(referent)
            }
            Type::Named(declared, arguments) => {
                arguments
                    .iter()
                    .any(|argument| self.nest_in(argument, visiting))
                    || self.nest_in_declaration(*declared, visiting)
            }
            _ => false,
        }
    }

    fn nest_in_declaration(
        &self,
        declared: BindingId,
        visiting: &mut FxHashSet<BindingId>,
    ) -> bool {
        visiting.insert(declared)
            && self
                .stored_types(declared)
                .into_iter()
                .any(|stored| self.nest_in(stored, visiting))
    }

    fn stored_types(&self, declared: BindingId) -> Vec<&'p Type> {
        let types = self.program.declarations.types();
        if let Some(definition) = types.structs().get(declared) {
            return definition.fields.iter().map(|(_, field)| field).collect();
        }
        types
            .enums()
            .get(declared)
            .into_iter()
            .flat_map(|definition| definition.payload_types())
            .collect()
    }
}
