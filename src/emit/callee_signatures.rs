use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::ownership::UntiedArguments;
use crate::types::{Scheme, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct CalleeSignatures<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    untied_by_callee: RefCell<FxHashMap<BindingId, Rc<FxHashSet<usize>>>>,
}

impl<'p> CalleeSignatures<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            program,
            plan,
            untied_by_callee: RefCell::default(),
        }
    }

    pub fn is_untied(&self, callee: &TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.untied_arguments_of(*binding).contains(&position)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => (self.program.template_borrows)
                .inline_scheme(&template.template)
                .is_some_and(|scheme| {
                    UntiedArguments::new(self.program)
                        .of_written_type(scheme)
                        .contains(&position)
                }),
            _ => false,
        }
    }

    pub fn part_naming_scheme(&self, callee: &TypedExpr) -> Option<&Scheme> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                let definition = self.plan.definition(*binding)?;
                UntiedArguments::new(self.program).scheme_that_names_each_part(definition)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                (self.program.template_borrows).inline_scheme(&template.template)
            }
            _ => None,
        }
    }

    fn untied_arguments_of(&self, callee: BindingId) -> Rc<FxHashSet<usize>> {
        let mut known = self.untied_by_callee.borrow_mut();
        let untied = known.entry(callee).or_insert_with(|| {
            let definition = self.plan.definition(callee);
            let untied = definition
                .map(|definition| UntiedArguments::new(self.program).of_call_to(definition));
            Rc::new(untied.unwrap_or_default())
        });
        Rc::clone(untied)
    }
}
