use super::construction_reading::ConstructionReading;
use super::value_reader::ValueReader;
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedAssignment, TypedExpr, TypedExprKind};

pub(super) struct OperationReading<'v, V> {
    values: &'v mut V,
}

impl<'v, 'r, V: ValueReader<'r>> OperationReading<'v, V> {
    pub(super) fn new(values: &'v mut V) -> Self {
        Self { values }
    }

    pub(super) fn read(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Recur(arguments) => self.next_round(arguments),
            TypedExprKind::Try { value, .. } => self.carried_by(value),
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => {
                self.values.read(value)
            }
            TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => self.construction(expr),
            TypedExprKind::Infer(_)
            | TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(_) => expr.ty.clone(),
        }
    }

    fn construction(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                ConstructionReading::new(self.values)
                    .variant(*variant, &order.in_field_order(payloads))
            }
            TypedExprKind::Assoc(owner, path, value) => {
                let path = path.map_keys(|key| key);
                ConstructionReading::new(self.values).changed(owner, &path, value)
            }
            TypedExprKind::Assign(assignment) => {
                self.assignment(assignment);
                expr.ty.clone()
            }
            TypedExprKind::TraitObject(value, _) => {
                self.values.read(value);
                expr.ty.clone()
            }
            _ => expr.ty.clone(),
        }
    }

    fn assignment(&mut self, assignment: &TypedAssignment) {
        let path = assignment
            .path
            .map_keys(|key| &assignment.arguments[*key].value);
        let (place, value) = (&assignment.place().value, &assignment.value().value);
        ConstructionReading::new(self.values).changed(place, &path, value);
    }

    fn next_round(&mut self, arguments: &[TypedArgument]) -> Type {
        let next: Vec<Type> = (arguments.iter())
            .map(|argument| self.values.read(&argument.value))
            .collect();
        let parameters = self
            .values
            .state()
            .rounds
            .last()
            .cloned()
            .unwrap_or_default();
        for (parameter, value) in parameters.iter().zip(&next) {
            self.values.meet(parameter, value);
        }
        self.values.state().open.holes.hole()
    }

    fn carried_by(&mut self, value: &TypedExpr) -> Type {
        let carrier = self.values.state().open.holes.opened(&value.ty);
        let read = self.values.read(value);
        self.values.meet(&carrier, &read);
        (carrier.parts().first()).map_or_else(
            || self.values.state().open.holes.hole(),
            |carried| (*carried).clone(),
        )
    }
}
