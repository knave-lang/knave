use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::changed_locals::ChangedLocals;
use crate::types::{
    TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) type Lenders = FxHashSet<BindingId>;

pub(super) struct ArgumentLenders<'a> {
    program: &'a TypedProgram,
    changed: Vec<ChangedLocals>,
    lenders_by_local: FxHashMap<BindingId, Lenders>,
}

impl<'a> ArgumentLenders<'a> {
    pub(super) fn of_parameters(program: &'a TypedProgram, lambda: &TypedLambda) -> Self {
        let mut lenders = Self {
            program,
            changed: (lambda.body.expressions())
                .map(ChangedLocals::in_value)
                .collect(),
            lenders_by_local: FxHashMap::default(),
        };
        for param in &lambda.params {
            lenders.record(param, Lenders::from_iter([param.binding]));
        }
        lenders
    }

    pub(super) fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if let Some(lenders) = self.of_value(value) {
            self.record(binder, lenders);
        }
    }

    fn record(&mut self, binder: &TypedBinder, lenders: Lenders) {
        let changes = (self.changed.iter()).any(|changed| changed.contains(binder.binding));
        if !changes && self.program.type_holds_borrow(&binder.ty) {
            self.lenders_by_local.insert(binder.binding, lenders);
        }
    }

    pub(super) fn of_arguments(&self, arguments: &[TypedArgument]) -> Option<Lenders> {
        Self::union(arguments.iter().map(|argument| self.of_argument(argument)))
    }

    fn of_argument(&self, argument: &TypedArgument) -> Option<Lenders> {
        if argument.lends_its_value() {
            None
        } else if self.program.type_holds_borrow(&argument.value.ty) {
            self.of_value(&argument.value)
        } else {
            Some(Lenders::default())
        }
    }

    fn of_value(&self, value: &TypedExpr) -> Option<Lenders> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(_) | TypedLeaf::Global(_, _)) => {
                Some(Lenders::default())
            }
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.lenders_by_local.get(binding).cloned()
            }
            TypedExprKind::Control(control) => {
                Self::union((control.tails().into_iter()).map(|tail| self.of_value(tail)))
            }
            _ => None,
        }
    }

    fn union(parts: impl IntoIterator<Item = Option<Lenders>>) -> Option<Lenders> {
        parts
            .into_iter()
            .try_fold(Lenders::default(), |mut lenders, part| {
                lenders.extend(part?);
                Some(lenders)
            })
    }
}
