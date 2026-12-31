use super::early_ends::EarlyEnds;
use crate::core::TemplateExpression;
use crate::types::{
    ClauseChoice, PassedCall, TypedBlock, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct PlainForms<'p> {
    ends: EarlyEnds<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'p> PlainForms<'p> {
    const READING_MACROS: [&'static str; 4] = ["format", "print", "println", "vec"];

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            ends: EarlyEnds::new(program),
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include_block(&self, block: &TypedBlock) -> bool {
        block.expressions().all(|value| self.include(value))
    }

    fn include(&self, value: &TypedExpr) -> bool {
        self.is_plain(value) && (value.children().into_iter()).all(|part| self.include(part))
    }

    fn is_plain(&self, value: &TypedExpr) -> bool {
        !self.ends.may_occur_at(value)
            && match &value.kind {
                TypedExprKind::Call(callee, arguments) => {
                    self.is_a_plain_call(&PassedCall { callee, arguments })
                }
                _ => true,
            }
    }

    fn is_a_plain_call(&self, call: &PassedCall<'_>) -> bool {
        !Self::is_a_loop(call) && (Self::is_a_method(call.callee) || self.runs_each(call))
    }

    fn is_a_loop(call: &PassedCall<'_>) -> bool {
        matches!(call.callee.kind, TypedExprKind::Fn(_))
    }

    fn is_a_method(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_, Some(_)))
        )
    }

    fn runs_each(&self, call: &PassedCall<'_>) -> bool {
        let operands = call.arguments.len();
        (self.clauses).read_selected_template(call.callee, true, |template| {
            (template.operation().expression()).is_ok_and(|text| {
                !EarlyEnds::may_occur_in(template.text())
                    && !Self::has(text, &Self::may_skip_an_operand)
                    && (0..operands).all(|position| {
                        Self::has(text, &|part| part.placeholder() == Some(position))
                    })
            })
        })
    }

    fn has(text: &TemplateExpression, sought: &impl Fn(&TemplateExpression) -> bool) -> bool {
        let parts = match text {
            TemplateExpression::Macro(_, Ok(operands)) => operands.iter().collect(),
            _ => text.children(),
        };
        sought(text) || parts.into_iter().any(|part| Self::has(part, sought))
    }

    fn may_skip_an_operand(text: &TemplateExpression) -> bool {
        match text {
            TemplateExpression::Macro(path, operands) => {
                operands.is_err() || !Self::ends_with(path, &Self::READING_MACROS)
            }
            _ => matches!(
                text,
                TemplateExpression::Block(_) | TemplateExpression::Match(..)
            ),
        }
    }

    fn ends_with(path: &[&str], names: &[&str]) -> bool {
        path.last().is_some_and(|name| names.contains(name))
    }
}
