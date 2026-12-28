use crate::core::{BindingId, EffectFreeOperator, ParsedTemplate};
use crate::ownership::operand_types::OperandTypes;
use crate::types::{
    ClauseChoice, ProgramDefinitions, TypedArgument, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram, TypedStructExpr, Unborrowed,
};

pub(super) struct ObservableEffects<'p> {
    program: &'p TypedProgram,
    types: OperandTypes<'p>,
}

impl<'p> ObservableEffects<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            types: OperandTypes::new(program),
        }
    }

    pub fn may_happen_in(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(leaf) if value.ty.parameters().is_some() => {
                self.computes_a_function(leaf)
            }
            TypedExprKind::Leaf(leaf) => self.may_happen_at(leaf),
            TypedExprKind::Fn(_) | TypedExprKind::Infer(_) => false,
            TypedExprKind::Call(callee, arguments) => {
                !self.only_computes(callee, arguments) || self.may_happen_in_a_part_of(value)
            }
            TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::Field(..))
            | TypedExprKind::Control(TypedControl::If(..)) => self.may_happen_in_a_part_of(value),
            _ => true,
        }
    }

    fn computes_a_function(&self, leaf: &TypedLeaf) -> bool {
        let TypedLeaf::Global(binding, _) = leaf else {
            return false;
        };
        let definition = ProgramDefinitions::new(self.program).find(*binding);
        definition.is_some_and(|definition| {
            !matches!(
                definition.value.kind,
                TypedExprKind::Fn(_) | TypedExprKind::Leaf(_)
            )
        })
    }

    fn may_happen_at(&self, leaf: &TypedLeaf) -> bool {
        match leaf {
            TypedLeaf::Literal(_) | TypedLeaf::Local(_) => false,
            TypedLeaf::Global(binding, _) => !self.is_a_named_literal(*binding),
            TypedLeaf::Rust(_) => true,
        }
    }

    fn is_a_named_literal(&self, binding: BindingId) -> bool {
        let definition = ProgramDefinitions::new(self.program).find(binding);
        definition.is_some_and(|definition| {
            matches!(
                definition.value.kind,
                TypedExprKind::Leaf(TypedLeaf::Literal(_))
            )
        })
    }

    fn may_happen_in_a_part_of(&self, value: &TypedExpr) -> bool {
        (value.children().into_iter()).any(|part| self.may_happen_in(part))
    }

    fn only_computes(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        let all_builtin = (arguments.iter())
            .all(|argument| self.types.is_builtin(Unborrowed::of(&argument.value.ty)));
        all_builtin
            && ClauseChoice::new(self.program).read_selected_template(callee, false, |template| {
                self.is_a_computation(template, arguments)
            })
    }

    fn is_a_computation(&self, template: &ParsedTemplate, arguments: &[TypedArgument]) -> bool {
        let operation = template.operation();
        EffectFreeOperator::of(&operation).is_some_and(|operator| {
            !operator.may_panic() || operation.shape().is_some() && self.are_floats(arguments)
        })
    }

    fn are_floats(&self, arguments: &[TypedArgument]) -> bool {
        (arguments.iter()).all(|argument| self.types.is_float(Unborrowed::of(&argument.value.ty)))
    }
}

#[cfg(test)]
mod tests {
    use super::ObservableEffects;
    use crate::ownership::lambda_source::LambdaSource;

    struct EffectFixture;

    impl EffectFixture {
        const DEFINITIONS: &'static str = "(defstruct bag :size int)\n(defenum shape (circle int) (dot))\n(def limit 3)\n(def start (+ limit 1))\n(def chosen (if (= limit 3) said said))\n(def alias said)\n(def clock (rust \"tick()\" int))\n(type said (fn (int) int))\n(defn said (n) (println n) n)";
        const LOCALS: &'static str = "(local v (vec 1 2))\n  (local n 1)\n  (local x 1.5)\n  (local r (ref n))\n  (local b (->bag 1))";

        fn may_happen_in(value: &str) -> bool {
            let source = LambdaSource::new(&format!(
                "{}\n(defn main ()\n  {}\n  (local value {value})\n  (println (len v) n x))",
                Self::DEFINITIONS,
                Self::LOCALS
            ));
            ObservableEffects::new(source.program()).may_happen_in(source.bound("value"))
        }
    }

    #[test]
    fn a_read_and_a_computation_that_cannot_panic_have_no_effect() {
        for value in [
            "1",
            "n",
            "limit",
            "said",
            "alias",
            "(ref n)",
            "(:size b)",
            "(shape/circle n)",
            "(deref r)",
            "(infer (said 1))",
            "(+ x 1.0)",
            "(- x)",
            "(< n 2)",
            "(= r 2)",
            "(if (< n 2) n 3)",
            "(fn () (said 1))",
        ] {
            assert!(!EffectFixture::may_happen_in(value), "{value}");
        }
    }

    #[test]
    fn a_call_a_changed_value_and_a_panic_are_effects() {
        for value in [
            "(said 1)",
            "(+ n 1)",
            "(- n)",
            "(at v 0)",
            "start",
            "clock",
            "chosen",
            "(rust \"tick()\" int)",
            "(->bag 1)",
            "(shape/circle (said 1))",
            "(:size (->bag (said 1)))",
            "(< (said 1) 2)",
            "(/ n 2)",
            "(if (< n 2) (said 1) 3)",
            "(do (set! n 2) 1)",
            "((fn () 1))",
        ] {
            assert!(EffectFixture::may_happen_in(value), "{value}");
        }
    }
}
