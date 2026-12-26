mod captured_place;

use super::moved_place::MovedPlace;
use crate::core::{BindingArena, BindingId};
use crate::source::Span;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};
pub use captured_place::CapturedPlace;

pub struct CapturedMove<'a> {
    lambda: Option<&'a TypedLambda>,
    bindings: &'a BindingArena,
}

impl<'a> CapturedMove<'a> {
    pub fn of(closure: &'a TypedExpr, bindings: &'a BindingArena) -> Self {
        let lambda = match &closure.kind {
            TypedExprKind::Fn(lambda) => Some(&**lambda),
            _ => None,
        };
        Self { lambda, bindings }
    }

    pub fn place(
        &self,
        capture: Option<BindingId>,
        is_moved_unless_called: impl Fn(BindingId) -> bool,
    ) -> Option<CapturedPlace> {
        let capture = capture?;
        let moved_part = self.lambda.and_then(|lambda| {
            let (_, span) = lambda.facts.first_moved_capture()?;
            let mut body = lambda.body.expressions();
            body.find_map(|expr| self.field_read_at(expr, span))
        });
        Some(match moved_part {
            Some(place) => CapturedPlace {
                place,
                is_moved_unless_called: false,
            },
            None => CapturedPlace {
                place: MovedPlace::whole(self.bindings.get(capture).name()),
                is_moved_unless_called: is_moved_unless_called(capture),
            },
        })
    }

    pub fn captured_type(&self, capture: BindingId) -> Option<&'a Type> {
        let mut body = self.lambda?.body.expressions();
        body.find_map(|expr| Self::type_in(expr, capture))
    }

    fn type_in(expr: &TypedExpr, capture: BindingId) -> Option<&Type> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if *local == capture => Some(&expr.ty),
            _ => (expr.children().into_iter()).find_map(|child| Self::type_in(child, capture)),
        }
    }

    fn field_read_at(&self, expr: &TypedExpr, span: Span) -> Option<MovedPlace> {
        match expr.field_place().filter(|place| place.reads_field()) {
            Some(place) if expr.span == span => Some(MovedPlace::of(&place, self.bindings).owned()),
            _ => expr
                .children()
                .into_iter()
                .find_map(|child| self.field_read_at(child, span)),
        }
    }
}
