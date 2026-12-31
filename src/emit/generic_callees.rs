use rustc_hash::FxHashMap;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use super::untyped::OpenFunctions;
use crate::core::BindingId;
use crate::types::TypedProgram;
use crate::types::stated_types::SettledCalls;

pub(super) struct GenericCallees<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    positions: RefCell<FxHashMap<BindingId, Option<Rc<GenericPositions>>>>,
    open_functions: OnceCell<OpenFunctions>,
    settled_calls: SettledCalls,
}

impl<'a> GenericCallees<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            positions: RefCell::new(FxHashMap::default()),
            open_functions: OnceCell::new(),
            settled_calls: SettledCalls::default(),
        }
    }

    pub(super) fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub(super) fn plan(&self) -> &'a EmitPlan<'a> {
        self.plan
    }

    pub(super) fn open_functions(&self) -> &OpenFunctions {
        self.open_functions
            .get_or_init(|| OpenFunctions::of(self.program, self.plan))
    }

    pub(super) fn settled_calls(&self) -> &SettledCalls {
        &self.settled_calls
    }

    pub(super) fn positions_of(&self, callee: BindingId) -> Option<Rc<GenericPositions>> {
        (self.positions.borrow_mut().entry(callee))
            .or_insert_with(|| self.positions_in_definition(callee).map(Rc::new))
            .clone()
    }

    fn positions_in_definition(&self, callee: BindingId) -> Option<GenericPositions> {
        let definition = self.plan.definition(callee)?;
        if let Some(template) = definition.template_with_a_type_left_out() {
            return GenericPositions::of_template(&template.type_expr);
        }
        let scheme = &definition.scheme;
        if scheme.params.is_empty() {
            return None;
        }
        GenericPositions::of_function(&scheme.params, &scheme.body)
    }
}
