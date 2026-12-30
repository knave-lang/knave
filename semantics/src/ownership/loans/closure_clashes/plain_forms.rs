use super::early_ends::EarlyEnds;
use super::lent_places::LentPlaces;
use crate::core::TemplateExpression;
use crate::types::{
    ClauseChoice, PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLeaf, TypedMatch, TypedProgram, TypedStructExpr,
};

pub struct PlainForms<'s, 'p> {
    program: &'p TypedProgram,
    places: &'s LentPlaces<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'s, 'p> PlainForms<'s, 'p> {
    const READING_MACROS: [&'static str; 4] = ["format", "print", "println", "vec"];
    const WILDCARD: &'static str = "_";

    pub fn new(program: &'p TypedProgram, places: &'s LentPlaces<'p>) -> Self {
        Self {
            program,
            places,
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include_block(&self, block: &TypedBlock) -> bool {
        (block.items.iter()).all(|item| !self.binds_no_name(item) && self.include(item.expr()))
    }

    fn binds_no_name(&self, item: &TypedBodyItem) -> bool {
        matches!(item, TypedBodyItem::Let(binder, _)
            if self.program.bindings.get(binder.binding).name() == Self::WILDCARD)
    }

    fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Fn(closure) => self.include_block(&closure.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.include_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.include_match(matched),
            _ => {
                self.is_plain(value)
                    && (value.children().into_iter()).all(|part| self.include(part))
            }
        }
    }

    fn include_match(&self, matched: &TypedMatch) -> bool {
        self.is_a_new_value(&matched.value)
            && self.include(&matched.value)
            && (matched.arms.iter()).all(|arm| self.include_block(&arm.body))
    }

    fn is_a_new_value(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(_))
            | TypedExprKind::Struct(TypedStructExpr::New(..))
            | TypedExprKind::Variant(..) => true,
            _ => PassedCall::of(value).is_some_and(|call| self.hold_each_operand(&call)),
        }
    }

    pub fn hold_each_operand(&self, call: &PassedCall<'_>) -> bool {
        self.places.called_function(call.callee).is_some() || self.build_a_tuple(call)
    }

    fn build_a_tuple(&self, call: &PassedCall<'_>) -> bool {
        (self.clauses).read_selected_template(call.callee, false, |template| {
            (template.operation().expression())
                .is_ok_and(|text| matches!(text.unwrapped(), TemplateExpression::Tuple(_)))
        })
    }

    fn is_plain(&self, value: &TypedExpr) -> bool {
        !EarlyEnds(self.program).may_occur_at(value)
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

    pub fn write_mut_before(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.clauses).read_selected_template(callee, false, |template| {
            (template.operation().expression())
                .is_ok_and(|text| Self::has(text, &|part| Self::is_mut_borrow(part, position)))
        })
    }

    fn is_mut_borrow(text: &TemplateExpression, position: usize) -> bool {
        matches!(text, TemplateExpression::Reference { mutable: true, value }
            if value.unwrapped().placeholder() == Some(position))
    }
}
