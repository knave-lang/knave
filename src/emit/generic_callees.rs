use rustc_hash::FxHashMap;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use super::generic_positions::GenericPositions;
use super::plan::EmitPlan;
use super::result_only_functions::ResultOnlyFunctions;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct GenericCallees<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    positions: RefCell<FxHashMap<BindingId, Option<Rc<GenericPositions>>>>,
    result_only: OnceCell<ResultOnlyFunctions>,
}

impl<'a> GenericCallees<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            positions: RefCell::new(FxHashMap::default()),
            result_only: OnceCell::new(),
        }
    }

    pub(super) fn plan(&self) -> &'a EmitPlan<'a> {
        self.plan
    }

    pub(super) fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub(super) fn result_only(&self) -> &ResultOnlyFunctions {
        self.result_only
            .get_or_init(|| ResultOnlyFunctions::of(self.program, self.plan))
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

    pub(super) fn with_positions<T>(
        &self,
        callee: &TypedExpr,
        read: impl FnOnce(Option<&GenericPositions>) -> T,
    ) -> T {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                read(self.positions_of(*binding).as_deref())
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                read(GenericPositions::of_template(template, &callee.ty).as_ref())
            }
            _ => read(None),
        }
    }
}
