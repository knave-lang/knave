use rustc_hash::FxHashMap;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use super::generic_positions::GenericPositions;
use super::open_functions::OpenFunctions;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub(super) struct GenericCallees<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    positions: RefCell<FxHashMap<BindingId, Option<Rc<GenericPositions>>>>,
    open_functions: OnceCell<OpenFunctions>,
}

impl<'a> GenericCallees<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            positions: RefCell::new(FxHashMap::default()),
            open_functions: OnceCell::new(),
        }
    }

    pub(super) fn plan(&self) -> &'a EmitPlan<'a> {
        self.plan
    }

    pub(super) fn open_functions(&self) -> &OpenFunctions {
        self.open_functions
            .get_or_init(|| OpenFunctions::of(self.program, self.plan))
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
