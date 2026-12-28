use super::borrow_path::BorrowPath;
use super::generic_flow::GenericFlow;
use crate::core::{PromotedCalls, TemplateExpression, TemplateValue};
use crate::ownership::block_calls::TraitMethodCallee;
use crate::types::{
    ClauseChoice, DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub struct ComputedValues<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'p> ComputedValues<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include(&self, value: &'p TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.include(result))
            }
            TypedExprKind::Call(..) if self.is_emitted_as_a_reference(value) => false,
            TypedExprKind::Call(callee, _) if self.runs_a_function(callee) => true,
            _ => self.include_by_type(value),
        }
    }

    pub fn include_by_type(&self, value: &TypedExpr) -> bool {
        self.is_built(value) && self.is_computed(value)
    }

    fn is_emitted_as_a_reference(&self, value: &'p TypedExpr) -> bool {
        match &value.kind {
            _ if value.ty.is_reference() => true,
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.is_emitted_as_a_reference(result))
            }
            TypedExprKind::Call(callee, arguments) => (self
                .given_back_whole(PassedCall { callee, arguments })
                .into_iter())
            .any(|given| self.is_emitted_as_a_reference(given)),
            _ => false,
        }
    }

    fn given_back_whole(&self, call: PassedCall<'p>) -> Vec<&'p TypedExpr> {
        (self.definitions.called_definition(call.callee))
            .and_then(|definition| GenericFlow::through(definition, BorrowPath::new(self.program)))
            .map_or_else(Vec::new, |flow| flow.given_back_whole(call))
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
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
            || TraitMethodCallee::method(self.program, callee).is_some()
            || (self.definitions.called_definition(callee))
                .is_some_and(|definition| definition.with_lambda().is_some())
    }
}
