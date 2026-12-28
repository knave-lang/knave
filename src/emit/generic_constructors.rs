mod pinned_constructor;

use rustc_hash::{FxHashMap, FxHashSet};

use super::function_slots::{FunctionSlotSearch, SlotTypes};
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::ownership::Subtree;
use crate::types::{
    CalledFunction, DefinitionTable, ProgramReach, TypedDefinition, TypedExpr, TypedProgram,
};
use pinned_constructor::PinnedConstructor;

pub(super) struct GenericConstructors<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    pinned: FxHashMap<BindingId, PinnedConstructor<'p>>,
}

impl GenericConstructors<'_> {
    pub(super) fn with_plan<T>(
        program: &TypedProgram,
        reach: &ProgramReach,
        emit: impl FnOnce(&EmitPlan) -> Result<T, Diagnostics>,
    ) -> Result<T, Diagnostics> {
        let mut generic = Vec::new();
        loop {
            let definitions = DefinitionTable::of(program).with_replaced(&generic);
            let plan = EmitPlan::build(program, reach, definitions)?;
            let needed = GenericConstructors::needed_by(program, &plan);
            if needed.is_empty() {
                return emit(&plan);
            }
            drop(plan);
            generic.extend(needed);
        }
    }
}

impl<'p> GenericConstructors<'p> {
    fn needed_by(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Vec<TypedDefinition> {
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
                let found = FunctionSlotSearch::of(self.program, self.plan, definition);
                SlotTypes::shared_results(&found.slots)
            })
            .collect()
    }

    fn constructs(&self, value: &TypedExpr) -> bool {
        (Subtree::of(value).into_iter())
            .filter_map(CalledFunction::global)
            .any(|function| self.pinned.contains_key(&function))
    }
}
