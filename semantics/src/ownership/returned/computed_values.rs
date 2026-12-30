use crate::core::{PromotedCalls, TemplateExpression, TemplateValue};
use crate::types::{
    ClauseChoice, DefinitionTable, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub struct ComputedValues<'p> {
    definitions: DefinitionTable<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'p> ComputedValues<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            definitions: DefinitionTable::of(program),
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include(&self, value: &TypedExpr) -> bool {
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
        match &part.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => true,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.is_part_computed(owner),
            TypedExprKind::Borrow(_, lent) => lent.place_root().is_some() || self.is_computed(lent),
            _ => self.is_computed(part),
        }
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
    }
}
