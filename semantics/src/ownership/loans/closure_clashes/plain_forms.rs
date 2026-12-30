use super::early_ends::EarlyEnds;
use crate::core::TemplateExpression;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::{
    ClauseChoice, PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct PlainForms<'p> {
    program: &'p TypedProgram,
    clauses: ClauseChoice<'p>,
}

impl<'p> PlainForms<'p> {
    const READING_MACROS: [&'static str; 4] = ["format", "print", "println", "vec"];
    const WILDCARD: &'static str = "_";

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include_block(&self, block: &TypedBlock) -> bool {
        (block.items.iter()).all(|item| !self.discards_a_place(item) && self.include(item.expr()))
    }

    fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Fn(closure) => self.include_block(&closure.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.include_block(block),
            _ => {
                self.is_plain(value)
                    && !EarlyEnds(self.program).may_occur_at(value)
                    && (value.children().into_iter()).all(|part| self.include(part))
            }
        }
    }

    fn is_plain(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                LoanPlace::of(&matched.value).is_none()
                    && (matched.arms.iter()).all(|arm| self.include_block(&arm.body))
            }
            TypedExprKind::Call(callee, arguments) if !Self::is_a_method(callee) => {
                self.runs_each(&PassedCall { callee, arguments })
            }
            _ => true,
        }
    }

    fn discards_a_place(&self, item: &TypedBodyItem) -> bool {
        matches!(item, TypedBodyItem::Let(binder, value)
            if self.program.bindings.get(binder.binding).name() == Self::WILDCARD
                && LoanPlace::of(value).is_some())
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
                TemplateExpression::Assignment(..)
                    | TemplateExpression::Block(_)
                    | TemplateExpression::Match(..)
            ),
        }
    }

    fn ends_with(path: &[&str], names: &[&str]) -> bool {
        path.last().is_some_and(|name| names.contains(name))
    }

    pub fn reads_a_part(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            (self.clauses).read_selected_template(call.callee, false, |template| {
                (template.operation().expression()).is_ok_and(|text| {
                    Self::has(text, &|part| matches!(part, TemplateExpression::Field(_)))
                })
            })
        }) || (value.children().into_iter()).any(|part| self.reads_a_part(part))
    }

    pub fn holds_each_operand(&self, call: &PassedCall<'_>) -> bool {
        (self.clauses).read_selected_template(call.callee, false, |template| {
            (template.operation().expression())
                .is_ok_and(|text| matches!(text.unwrapped(), TemplateExpression::Tuple(_)))
        })
    }
}
