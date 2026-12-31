use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::function_uses::{DefinitionUses, FunctionUses, UseTypes};
use crate::types::pinning::InstantiationReport;
use crate::types::ty::{GenericId, Type, TypeVar};
use crate::types::typed::TypedProgram;

struct DisputedFunction {
    scheme: Type,
    literals: Vec<GenericId>,
}

#[derive(Clone, Default)]
pub struct DisputedLiterals {
    functions: Rc<FxHashMap<BindingId, DisputedFunction>>,
}

impl DisputedLiterals {
    pub fn of(report: &InstantiationReport, typed: &TypedProgram) -> Self {
        let functions = (report.uses().iter())
            .filter(|(_, uses)| !uses.target().is_written())
            .filter_map(|(binding, uses)| {
                let literals = Self::disputed_in(uses, report.uses(), typed);
                let scheme = uses.target().body().clone();
                (!literals.is_empty()).then_some((binding, DisputedFunction { scheme, literals }))
            })
            .collect();
        Self {
            functions: Rc::new(functions),
        }
    }

    fn disputed_in(
        function: &FunctionUses,
        uses: &DefinitionUses,
        typed: &TypedProgram,
    ) -> Vec<GenericId> {
        (function.target().literals().iter())
            .filter(|literal| Self::is_disputed(*literal, uses, typed))
            .collect()
    }

    fn is_disputed(literal: GenericId, uses: &DefinitionUses, typed: &TypedProgram) -> bool {
        let sharing = (uses.functions_over(literal).iter()).filter_map(|member| uses.of(*member));
        let mut passed = sharing
            .flat_map(|function| function.uses_of(literal))
            .filter_map(|(_, used)| used.traced(literal))
            .flatten()
            .filter(|ty| Self::is_known(ty, typed));
        passed.next().is_some_and(|first| {
            matches!(first, Type::Generic(_)) || passed.any(|other| other != first)
        })
    }

    fn is_known(ty: &Type, typed: &TypedProgram) -> bool {
        match ty {
            Type::Generic(generic) => typed.generic_origins.literal(*generic).is_none(),
            _ => ty.is_concrete(),
        }
    }

    pub(super) fn variables_of(&self, function: BindingId, inferred: &Type) -> Vec<TypeVar> {
        let Some(DisputedFunction { scheme, literals }) = self.functions.get(&function) else {
            return Vec::new();
        };
        let given = UseTypes::of(literals, scheme, inferred);
        (literals.iter())
            .filter_map(|literal| match given.given_to(*literal) {
                Some(Type::Var(var)) => Some(*var),
                _ => None,
            })
            .collect()
    }
}
