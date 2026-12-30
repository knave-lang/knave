use std::iter;

use super::parameters::written_parameter::WrittenParameter;
use super::text_position::TextPositions;
use crate::core::{BinderOrigin, BindingId};
use crate::ownership::Subtree;
use crate::ownership::lent_text_origin::LentTextOrigin;
use crate::ownership::place_read::PlaceRead;
use crate::ownership::text::refusals::text_holder::TextHolder;
use crate::ownership::written_functions::WrittenFunctions;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub struct TextNames<'p> {
    program: &'p TypedProgram,
}

impl<'p> TextNames<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn is_generated(&self, binding: BindingId) -> bool {
        self.program.synthetic_bindings.contains(&binding)
            || self.program.bindings.origins().of(binding) != BinderOrigin::Written
    }

    pub fn origin_at(&self, span: Span) -> LentTextOrigin<'p> {
        let written: Vec<_> = (self.written_at(span).into_iter())
            .filter(|expr| !matches!(expr.kind, TypedExprKind::Borrow(..)))
            .collect();
        let texts = (written.iter())
            .filter(|expr| TextPositions::holds_top_text(&expr.ty))
            .count();
        match written.first() {
            Some(outermost) if texts == 1 && TextPositions::holds_top_text(&outermost.ty) => {
                self.user_origin(outermost)
            }
            Some(outermost) if texts == 0 && TextPositions::holds_text(&outermost.ty) => {
                LentTextOrigin::Inside(self.holder_of(outermost))
            }
            None => LentTextOrigin::User(None),
            _ => LentTextOrigin::Macro,
        }
    }

    fn user_origin(&self, written: &TypedExpr) -> LentTextOrigin<'p> {
        match PlaceRead::of(written, &self.program.bindings) {
            None if matches!(written.kind, TypedExprKind::Call(..)) => LentTextOrigin::Call,
            place => LentTextOrigin::User(place),
        }
    }

    pub fn holder_at(&self, span: Span) -> TextHolder {
        (self.written_at(span).first()).map_or(TextHolder::Other, |written| self.holder_of(written))
    }

    fn holder_of(&self, written: &TypedExpr) -> TextHolder {
        TextHolder::of(&written.ty, self.program.declarations.types().rust_types())
    }

    fn written_at(&self, span: Span) -> Vec<&'p TypedExpr> {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| {
                (Subtree::of(&definition.value).into_iter())
                    .filter(|expr| expr.span == span)
                    .collect::<Vec<_>>()
            })
            .find(|written| !written.is_empty())
            .unwrap_or_default()
    }

    pub fn written_parameter(&self, parameter: BindingId) -> Option<WrittenParameter<'p>> {
        let (function, written_in, binder) = (self.named_functions())
            .flat_map(|(function, value, lambda)| {
                (lambda.params.iter()).map(move |binder| (function, value.span, binder))
            })
            .find(|(_, _, binder)| binder.binding == parameter)?;
        Some(WrittenParameter {
            function: WrittenFunctions::new(self.program).name(function)?,
            binder,
            written_in,
        })
    }

    pub fn parameter_at(&self, function: BindingId, position: usize) -> Option<&'p str> {
        let (_, _, lambda) = (self.named_functions()).find(|(named, ..)| *named == function)?;
        Some(self.name(lambda.params.get(position)?.binding))
    }

    fn named_functions(&self) -> impl Iterator<Item = (BindingId, &'p TypedExpr, &'p TypedLambda)> {
        (self.program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| {
                let locals = definition.value.let_bindings().into_iter();
                iter::once((definition.binding, &definition.value))
                    .chain(locals.map(|(binder, value)| (binder.binding, value)))
            })
            .filter_map(|(function, value)| match &value.kind {
                TypedExprKind::Fn(lambda) => Some((function, value, &**lambda)),
                _ => None,
            })
    }

    pub fn name(&self, binding: BindingId) -> &'p str {
        self.program.bindings.get(binding).name()
    }
}
