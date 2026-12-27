use super::effect_free_functions::EffectFreeFunctions;
use super::implemented_rust_traits::ImplementedRustTraits;
use crate::core::{DropTrait, Expr, ExprKind, Leaf, MapOperation};
use crate::expand::Program;
use crate::stack::DeepRecursion;

pub struct EffectFreeValues<'p> {
    functions: EffectFreeFunctions<'p>,
    program_has_destructor: bool,
}

impl<'p> EffectFreeValues<'p> {
    pub fn new(program: &'p Program) -> Self {
        let implemented = ImplementedRustTraits::of(program);
        Self {
            program_has_destructor: implemented.contain(DropTrait::PATH),
            functions: EffectFreeFunctions::new(program, implemented),
        }
    }

    pub fn drops_without_effect(&self, value: &Expr) -> bool {
        let names_a_value = matches!(value.kind(), ExprKind::Leaf(Leaf::Var(_)));
        !(names_a_value && self.program_has_destructor) && self.only_computes(value)
    }

    fn only_computes(&self, value: &Expr) -> bool {
        DeepRecursion::guard(|| {
            self.is_effect_free_step(value)
                && Self::evaluated_parts(value)
                    .into_iter()
                    .all(|part| self.only_computes(part))
        })
    }

    fn is_effect_free_step(&self, value: &Expr) -> bool {
        match value.kind() {
            ExprKind::Leaf(leaf) => !matches!(leaf, Leaf::Rust(_)),
            ExprKind::Call(callee, _) => self.is_effect_free_call(callee),
            ExprKind::MapAt(MapOperation::First | MapOperation::Second, ..) => {
                !self.program_has_destructor
            }
            ExprKind::MapAt(operation, ..) => !matches!(operation, MapOperation::Update),
            ExprKind::Infer(_) | ExprKind::Borrow(..) | ExprKind::Deref(_) => true,
            ExprKind::Fn(_)
            | ExprKind::Struct(_)
            | ExprKind::Variant(..)
            | ExprKind::LabeledVariant(..)
            | ExprKind::Assoc(_) => !self.program_has_destructor,
            _ => false,
        }
    }

    fn evaluated_parts(value: &Expr) -> Vec<&Expr> {
        match value.kind() {
            ExprKind::Fn(_) | ExprKind::Infer(_) => Vec::new(),
            ExprKind::Call(_, arguments) => arguments.iter().collect(),
            _ => value.children(),
        }
    }

    fn is_effect_free_call(&self, callee: &Expr) -> bool {
        if self.program_has_destructor {
            self.functions.is_operator_that_keeps_its_arguments(callee)
        } else {
            self.functions.is_operator(callee) || self.functions.only_builds_a_struct(callee)
        }
    }
}
