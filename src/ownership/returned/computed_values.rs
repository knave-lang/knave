use super::emitted_value::EmittedValue;
use crate::core::{PromotedCalls, TemplateExpression, TemplateValue};
use crate::ownership::block_calls::TraitMethodCallee;
use crate::ownership::regions::UserRust;
use crate::types::{
    ClauseChoice, DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

#[derive(PartialEq)]
enum RunningCallees {
    Definitions,
    EveryFunction,
}

pub struct ComputedValues<'p> {
    running: RunningCallees,
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    clauses: ClauseChoice<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> ComputedValues<'p> {
    pub fn by_every_function(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self::by(RunningCallees::EveryFunction, program, definitions)
    }

    pub fn by_definitions(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self::by(RunningCallees::Definitions, program, definitions)
    }

    fn by(
        running: RunningCallees,
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
    ) -> Self {
        Self {
            running,
            program,
            definitions,
            clauses: ClauseChoice::new(program),
            user_rust: UserRust::of(program),
        }
    }

    pub fn include(&self, emitted: &EmittedValue<'p>) -> bool {
        match &emitted.value().kind {
            TypedExprKind::Control(_) => {
                emitted.choices().iter().any(|result| self.include(result))
            }
            TypedExprKind::Call(..) if emitted.is_a_reference() => false,
            TypedExprKind::Call(callee, _) if self.user_rust.implements(callee) => false,
            TypedExprKind::Call(callee, _) if self.runs_a_function(callee) => true,
            _ => self.include_by_type(emitted.value()),
        }
    }

    pub fn include_by_type(&self, value: &TypedExpr) -> bool {
        self.is_built(value) && self.is_computed(value)
    }

    fn is_built(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_none_or(|call| {
            (self.clauses).read_selected_template(call.callee, true, |template| {
                (template.operation().expression())
                    .is_ok_and(|text| TemplateValue::of(text).is_built())
            })
        })
    }

    fn is_computed(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Call(callee, _) if self.runs_a_function(callee) => true,
            TypedExprKind::Call(callee, arguments)
                if matches!(callee.kind, TypedExprKind::Leaf(_)) =>
            {
                self.is_call_computed(callee, arguments)
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                fields.iter().any(|(_, field)| self.is_part_computed(field))
            }
            TypedExprKind::Variant(_, payloads, _) => payloads
                .iter()
                .any(|payload| self.is_part_computed(payload)),
            _ => false,
        }
    }

    fn is_part_computed(&self, part: &TypedExpr) -> bool {
        matches!(part.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) || self.is_computed(part)
    }

    fn is_call_computed(&self, callee: &TypedExpr, arguments: &[TypedArgument]) -> bool {
        self.clauses
            .read_selected_template(callee, None, |template| {
                Some(
                    (template.operation().expression())
                        .is_ok_and(|text| self.is_text_computed(text, arguments)),
                )
            })
            .unwrap_or_else(|| {
                (arguments.iter()).any(|argument| self.is_part_computed(&argument.value))
            })
    }

    fn is_text_computed(&self, text: &TemplateExpression, arguments: &[TypedArgument]) -> bool {
        let value = TemplateValue::of(text);
        value.any_part(&PromotedCalls::is_a_call)
            || (arguments.iter().enumerate()).any(|(position, argument)| {
                let placeholder = TemplateExpression::Placeholder(position);
                value.any_part(&|part| *part == placeholder)
                    && self.is_part_computed(&argument.value)
            })
    }

    fn runs_a_function(&self, callee: &TypedExpr) -> bool {
        (self.definitions.called_definition(callee))
            .is_some_and(|definition| definition.with_lambda().is_some())
            || self.running == RunningCallees::EveryFunction
                && self.runs_a_closure_or_a_method(callee)
    }

    fn runs_a_closure_or_a_method(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            || TraitMethodCallee::method(self.program, callee).is_some()
    }
}
