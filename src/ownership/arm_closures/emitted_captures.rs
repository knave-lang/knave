use super::literal_capture::LiteralCapture;
use crate::core::{BindingId, WrittenArguments};
use crate::ownership::subtree::Subtree;
use crate::types::{ClauseChoice, PassedCall, TypedExpr, TypedProgram};

type EmitsArgument = fn(&WrittenArguments, usize) -> bool;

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
        if let Some(local) = self.first_outer_local(closure, WrittenArguments::hold) {
            return LiteralCapture::Local(local);
        }
        match self.first_outer_local(closure, Self::may_emit) {
            Some(_) => LiteralCapture::Unsettled,
            None => LiteralCapture::Nothing,
        }
    }

    fn may_emit(written: &WrittenArguments, argument: usize) -> bool {
        written.hold(argument) || written.repeat_or_change_order()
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
        let written = (self.clauses).read_selected_template(callee, None, |template| {
            Some(WrittenArguments::of(template))
        });
        let emitted = (arguments.iter().enumerate())
            .filter(|(position, _)| {
                (written.as_ref()).is_none_or(|written| emits(written, *position))
            })
            .map(|(_, argument)| &argument.value);
        std::iter::once(callee).chain(emitted).collect()
    }
}
