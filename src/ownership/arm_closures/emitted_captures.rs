use super::literal_capture::LiteralCapture;
use crate::core::{BindingId, PlaceholderOrder};
use crate::ownership::subtree::Subtree;
use crate::types::{ClauseChoice, PassedCall, TypedExpr, TypedProgram};

type EmitsArgument = fn(&PlaceholderOrder, usize) -> bool;

pub struct EmittedCaptures<'p> {
    clauses: ClauseChoice<'p>,
}

impl<'p> EmittedCaptures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn of(&self, closure: &TypedExpr) -> LiteralCapture {
        if let Some(local) = self.first_outer_local(closure, PlaceholderOrder::holds) {
            return LiteralCapture::Local(local);
        }
        match self.first_outer_local(closure, Self::may_emit) {
            Some(_) => LiteralCapture::Unsettled,
            None => LiteralCapture::Nothing,
        }
    }

    fn may_emit(order: &PlaceholderOrder, argument: usize) -> bool {
        order.holds(argument) || order.repeats_or_reorders_arguments()
    }

    fn first_outer_local(&self, closure: &TypedExpr, emits: EmitsArgument) -> Option<BindingId> {
        let emitted = Subtree::reached(closure, |expr| self.emitted_children(expr, emits));
        Subtree::first_outer_local(&emitted)
    }

    fn emitted_children<'e>(
        &self,
        expr: &'e TypedExpr,
        emits: EmitsArgument,
    ) -> Vec<&'e TypedExpr> {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) else {
            return expr.children();
        };
        let order = (self.clauses).read_selected_template(callee, None, |template| {
            Some(PlaceholderOrder::of(template))
        });
        let emitted = (arguments.iter().enumerate())
            .filter(|(position, _)| (order.as_ref()).is_none_or(|order| emits(order, *position)))
            .map(|(_, argument)| &argument.value);
        std::iter::once(callee).chain(emitted).collect()
    }
}
