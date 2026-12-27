use rustc_hash::FxHashSet;

use crate::ownership::dropped_temporaries::DroppedTemporaries;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda};

pub struct WrittenBorrows<'e> {
    borrowed: Vec<&'e TypedExpr>,
}

impl<'e> WrittenBorrows<'e> {
    pub fn returned_by(lambda: &'e TypedLambda) -> Self {
        Self {
            borrowed: lambda.body.tail().map(Self::given_by).unwrap_or_default(),
        }
    }

    fn given_by(value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Borrow(_, borrowed) => vec![borrowed],
            TypedExprKind::Control(control) => {
                (control.results().into_iter().flat_map(Self::given_by)).collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn of_temporaries(&self, temporaries: &DroppedTemporaries) -> FxHashSet<Span> {
        (self.borrowed.iter())
            .filter_map(|borrowed| temporaries.lent_to_a_call(borrowed))
            .map(|dropped| dropped.span())
            .collect()
    }
}
