use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::rc::Rc;

use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use super::shared_functions::SharingStructs;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub(super) struct GenericCallees<'a> {
    plan: &'a EmitPlan<'a>,
    sharing_structs: SharingStructs,
    positions: RefCell<FxHashMap<BindingId, Option<Rc<GenericPositions>>>>,
}

impl<'a> GenericCallees<'a> {
    pub(super) fn new(program: &TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            plan,
            sharing_structs: SharingStructs::among(program.declarations.types().structs()),
            positions: RefCell::new(FxHashMap::default()),
        }
    }

    pub(super) fn plan(&self) -> &'a EmitPlan<'a> {
        self.plan
    }

    pub(super) fn sharing_structs(&self) -> &SharingStructs {
        &self.sharing_structs
    }

    pub(super) fn positions_of(&self, callee: BindingId) -> Option<Rc<GenericPositions>> {
        let scheme = &self.plan.definition(callee)?.scheme;
        if scheme.params.is_empty() {
            return None;
        }
        self.positions
            .borrow_mut()
            .entry(callee)
            .or_insert_with(|| {
                GenericPositions::of_function(&scheme.params, &scheme.body).map(Rc::new)
            })
            .clone()
    }
}
