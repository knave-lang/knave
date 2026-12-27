use rustc_hash::{FxHashMap, FxHashSet};

use super::function_slots::{FunctionSlotSearch, SlotTypes};
use super::pinned_constructor::PinnedConstructor;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::ownership::Subtree;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct GenericConstructors<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    pinned: FxHashMap<BindingId, PinnedConstructor<'p>>,
}

impl<'p> GenericConstructors<'p> {
    pub(super) fn needed_by(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
    ) -> Vec<TypedDefinition> {
        let types = program.declarations.types();
        let pinned: FxHashMap<BindingId, PinnedConstructor<'p>> = Self::reached(plan)
            .filter_map(|definition| {
                Some((
                    definition.binding,
                    PinnedConstructor::of(definition, types)?,
                ))
            })
            .collect();
        if pinned.is_empty() {
            return Vec::new();
        }
        let constructors = Self {
            program,
            plan,
            pinned,
        };
        constructors.reopened()
    }

    fn reached(plan: &'p EmitPlan<'p>) -> impl Iterator<Item = &'p TypedDefinition> {
        (plan.reached().iter()).filter_map(|binding| plan.definition(*binding))
    }

    fn reopened(&self) -> Vec<TypedDefinition> {
        let shared = self.shared();
        (self.pinned.iter())
            .filter_map(|(binding, constructor)| {
                let params = if shared.contains(binding)
                    || constructor.borrows_beside_a_function(self.program)
                {
                    constructor.function_params()
                } else {
                    constructor.params_of_functions_in_two_fields()
                };
                (!params.is_empty()).then(|| constructor.generic_in(params))
            })
            .collect()
    }

    fn shared(&self) -> FxHashSet<BindingId> {
        Self::reached(self.plan)
            .filter(|definition| self.constructs(&definition.value))
            .flat_map(|definition| {
                let slots = FunctionSlotSearch::of(self.program, self.plan, &definition.value);
                SlotTypes::shared_results(&slots)
            })
            .collect()
    }

    fn constructs(&self, value: &TypedExpr) -> bool {
        (Subtree::of(value).into_iter()).any(|part| match part.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.pinned.contains_key(&function)
            }
            _ => false,
        })
    }
}
