use std::rc::Rc;

use super::constant_answers::ConstantAnswers;
use crate::core::{BindingId, RustTemplate};
use crate::types::clause_choice::ClauseChoice;
use crate::types::definition_lookup::DefinitionLookup;
use crate::types::typed::{
    TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct ConstantDefinitions<'p, 'd, D: DefinitionLookup<'p>> {
    program: &'p TypedProgram,
    definitions: &'d D,
    answers: &'d ConstantAnswers,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Unsettled(BindingId);

impl<'p, 'd, D: DefinitionLookup<'p>> ConstantDefinitions<'p, 'd, D> {
    const MACRO_CALLS: [&'static str; 3] = ["!(", "![", "!{"];

    pub fn new(
        program: &'p TypedProgram,
        definitions: &'d D,
        answers: &'d ConstantAnswers,
    ) -> Self {
        Self {
            program,
            definitions,
            answers,
        }
    }

    pub fn is_const_evaluable(&self, expr: &TypedExpr) -> bool {
        loop {
            match self.evaluate(expr) {
                Ok(answer) => return answer,
                Err(Unsettled(binding)) => self.settle(binding),
            }
        }
    }

    fn settle(&self, binding: BindingId) {
        let mut settling = vec![binding];
        self.answers.begin_settling(binding);
        while let Some(&current) = settling.last() {
            match self.evaluate_definition(current) {
                Ok(true) => {
                    self.answers.settle_as_const(current);
                    settling.pop();
                }
                Ok(false) => {
                    self.answers.settle_as_not_const(current);
                    settling.pop();
                }
                Err(Unsettled(dependency)) => {
                    self.answers.begin_settling(dependency);
                    settling.push(dependency);
                }
            }
        }
    }

    fn evaluate_definition(&self, binding: BindingId) -> Result<bool, Unsettled> {
        match self.definition(binding) {
            Some(definition) => self.evaluate(&definition.value),
            None => Ok(false),
        }
    }

    fn evaluate(&self, expr: &TypedExpr) -> Result<bool, Unsettled> {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.evaluate_leaf(leaf),
            TypedExprKind::Call(callee, arguments) => {
                Ok(self.evaluate_callee(callee)? && self.evaluate_arguments(arguments)?)
            }
            _ => Ok(false),
        }
    }

    fn evaluate_arguments(&self, arguments: &[TypedArgument]) -> Result<bool, Unsettled> {
        arguments
            .iter()
            .map(|argument| self.evaluate(&argument.value))
            .find(|answer| *answer != Ok(true))
            .unwrap_or(Ok(true))
    }

    fn evaluate_callee(&self, callee: &TypedExpr) -> Result<bool, Unsettled> {
        match self.called_template(callee) {
            Some(template) => Ok(Self::is_operator_template(&template.template)),
            None => self.evaluate(callee),
        }
    }

    fn called_template(&self, callee: &TypedExpr) -> Option<Rc<RustTemplate>> {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind else {
            return None;
        };
        let definition = self.definition(binding)?;
        let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &definition.value.kind else {
            return None;
        };
        Some(ClauseChoice::new(self.program).for_call(template, definition, &callee.ty))
    }

    fn evaluate_leaf(&self, leaf: &TypedLeaf) -> Result<bool, Unsettled> {
        match leaf {
            TypedLeaf::Literal(_) => Ok(true),
            TypedLeaf::Global(binding, _) => {
                self.answers.answer(*binding).ok_or(Unsettled(*binding))
            }
            TypedLeaf::Rust(template) => Ok(Self::is_operator_template(&template.template)),
            TypedLeaf::Local(_) => Ok(false),
        }
    }

    fn definition(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        self.definitions.definition(binding)
    }

    fn is_operator_template(text: &str) -> bool {
        let is_plain_value = text.chars().all(char::is_alphanumeric);
        let calls_something =
            Self::MACRO_CALLS.iter().any(|call| text.contains(call)) || text.contains(['.', '(']);
        is_plain_value || !calls_something
    }
}

#[cfg(test)]
mod tests {
    use super::ConstantDefinitions;
    use crate::core::BindingId;
    use crate::types::typed_program_fixture::TypedProgramFixture;
    use crate::types::{
        ConstantAnswers, DefinitionLookup, DefinitionTable, TypedDefinition, TypedExpr,
    };

    struct NoDefinitions;

    impl<'p> DefinitionLookup<'p> for NoDefinitions {
        fn definition(&self, _: BindingId) -> Option<&'p TypedDefinition> {
            None
        }
    }

    struct ConstantFixture {
        typed: TypedProgramFixture,
    }

    impl ConstantFixture {
        const CHAIN_LENGTH: usize = 20_000;
        const DEPENDS_ON_A_CYCLE: &str = "(def first (+ second 1))\n(def second (+ third 1))\n(def third (+ fourth 1))\n(def fourth (+ third 1))\n(defn main () (println (the i64 first)))";
        const READS_A_LOCAL: &str =
            "(defn main ()\n  (local base 1)\n  (local next (+ base 1))\n  (println next))";
        const ADDS_TO_A_CONSTANT: &str =
            "(def base 1)\n(def next (+ base 1))\n(defn main () (println next))";
        const MUTUALLY_DEPENDENT: &str = "(def first (+ second 1))\n(def second (+ first 1))\n(defn main () (println (the i64 first)))";

        fn new(source: &str) -> Self {
            Self {
                typed: TypedProgramFixture::new(source),
            }
        }

        fn chain() -> Self {
            let links = (1..=Self::CHAIN_LENGTH)
                .map(|link| format!("(def value-{link} (+ value-{} 1))\n", link - 1))
                .collect::<String>();
            Self::new(&format!(
                "(def value-0 1)\n{links}(defn main () (println value-{}))",
                Self::CHAIN_LENGTH
            ))
        }

        fn is_const(&self, name: &str) -> bool {
            let program = self.typed.program();
            self.judge(
                &DefinitionTable::of(program),
                self.typed.definition_value(name),
            )
        }

        fn is_const_without_definitions(&self, name: &str) -> bool {
            self.judge(&NoDefinitions, self.typed.definition_value(name))
        }

        fn is_last_local_const(&self) -> bool {
            let program = self.typed.program();
            self.judge(
                &DefinitionTable::of(program),
                self.typed.last_let_value("main"),
            )
        }

        fn judge<'p, D: DefinitionLookup<'p>>(
            &'p self,
            definitions: &D,
            value: &TypedExpr,
        ) -> bool {
            ConstantDefinitions::new(
                self.typed.program(),
                definitions,
                &ConstantAnswers::default(),
            )
            .is_const_evaluable(value)
        }
    }

    #[test]
    fn the_end_of_a_long_chain_of_constants_is_const() {
        let fixture = ConstantFixture::chain();
        assert!(fixture.is_const(&format!("value-{}", ConstantFixture::CHAIN_LENGTH)));
    }

    #[test]
    fn definitions_that_depend_on_each_other_are_not_const() {
        let fixture = ConstantFixture::new(ConstantFixture::MUTUALLY_DEPENDENT);
        assert!(!fixture.is_const("first"));
    }

    #[test]
    fn a_definition_that_depends_on_a_cycle_is_not_const() {
        let fixture = ConstantFixture::new(ConstantFixture::DEPENDS_ON_A_CYCLE);
        assert!(!fixture.is_const("first"));
    }

    #[test]
    fn a_global_without_a_definition_is_not_const() {
        let fixture = ConstantFixture::new(ConstantFixture::ADDS_TO_A_CONSTANT);
        assert!(fixture.is_const("next"));
        assert!(!fixture.is_const_without_definitions("next"));
    }

    #[test]
    fn a_value_that_reads_a_local_is_not_const() {
        let fixture = ConstantFixture::new(ConstantFixture::READS_A_LOCAL);
        assert!(!fixture.is_last_local_const());
    }

    #[test]
    fn settling_a_definition_answers_for_it_and_what_it_reads() {
        let fixture = ConstantFixture::new(ConstantFixture::ADDS_TO_A_CONSTANT);
        let program = fixture.typed.program();
        let definitions = DefinitionTable::of(program);
        let answers = ConstantAnswers::default();
        let next = fixture.typed.definition("next").binding;
        ConstantDefinitions::new(program, &definitions, &answers).settle(next);
        assert_eq!(answers.answer(next), Some(true));
        let base = fixture.typed.definition("base").binding;
        assert_eq!(answers.answer(base), Some(true));
    }
}
