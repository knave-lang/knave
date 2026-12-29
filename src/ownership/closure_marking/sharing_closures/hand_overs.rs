use rustc_hash::FxHashSet;

use crate::core::{ArgumentUse, BindingId};
use crate::ownership::closure_passes::ClosurePasses;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::{ClosureHandOvers, ValueUse};
use crate::types::{
    PassedCall, ReadUsage, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub struct HandOvers<'p> {
    passes: ClosurePasses<'p>,
    taken: Vec<ValueUse>,
    possibly_taken: Vec<ValueUse>,
    copied_locals: Vec<BindingId>,
    copied_in_place: FxHashSet<LambdaAddress>,
    enclosed: FxHashSet<LambdaAddress>,
}

impl<'p> HandOvers<'p> {
    pub fn within(lambda: &TypedLambda, program: &'p TypedProgram) -> Self {
        let mut found = Self {
            passes: ClosurePasses::new(program),
            taken: Vec::new(),
            possibly_taken: Vec::new(),
            copied_locals: Vec::new(),
            copied_in_place: FxHashSet::default(),
            enclosed: FxHashSet::default(),
        };
        for (binder, value) in lambda.body.let_bindings() {
            found.passes.record(binder.binding, value);
        }
        found.take_each(lambda.body.expressions());
        found
    }

    pub fn of_a_borrowing(&self, closure: &TypedLambda) -> ClosureHandOvers {
        ClosureHandOvers {
            unreported: [self.taken.as_slice(), &self.possibly_taken].concat(),
            ..self.of_an_owning(closure)
        }
    }

    pub fn of_an_owning(&self, closure: &TypedLambda) -> ClosureHandOvers {
        ClosureHandOvers {
            unreported: self.possibly_taken.clone(),
            copied_locals: self.copied_locals.clone(),
            is_copied_in_place: (self.copied_in_place).contains(&LambdaAddress::of(closure)),
            is_enclosed: self.enclosed.contains(&LambdaAddress::of(closure)),
        }
    }

    fn take_each<'e>(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        values.into_iter().for_each(|value| self.take(value));
    }

    fn take(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Borrow(_, place)
            | TypedExprKind::Deref(place)
            | TypedExprKind::Struct(TypedStructExpr::Field(place, _)) => self.lend(place),
            _ => match (Self::named_local(value), PassedCall::of(value)) {
                (Some(local), _) => self.taken.push(local),
                (_, Some(call)) => self.call(&call),
                _ => self.take_each(value.children()),
            },
        }
    }

    fn call(&mut self, call: &PassedCall<'_>) {
        self.lend(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            if ReadUsage::of_argument(argument) == ReadUsage::Borrow {
                self.lend(&argument.value);
            } else {
                self.pass(&argument.value, self.passes.use_of(call.callee, position));
            }
        }
    }

    fn pass(&mut self, value: &TypedExpr, used: ArgumentUse) {
        match used {
            ArgumentUse::Lent => self.lend(value),
            ArgumentUse::Unknown => self.possibly_take(value),
            ArgumentUse::Taken => self.take(value),
            ArgumentUse::Cloned => self.clone_each(value),
            ArgumentUse::TakenInside => self.take_inside(value),
            ArgumentUse::TakenTwice => self.take_twice(value),
        }
    }

    fn lend(&mut self, value: &TypedExpr) {
        if Self::named_local(value).is_none() {
            self.take(value);
        }
    }

    fn possibly_take(&mut self, value: &TypedExpr) {
        match Self::named_local(value) {
            Some(local) => self.possibly_taken.push(local),
            None => self.take(value),
        }
    }

    fn clone_each(&mut self, value: &TypedExpr) {
        self.record_copied(value);
        self.lend(value);
    }

    fn take_twice(&mut self, value: &TypedExpr) {
        self.record_copied(value);
        self.take(value);
    }

    fn take_inside(&mut self, value: &TypedExpr) {
        self.enclosed.extend(Self::written_closures_of(value));
        self.take(value);
    }

    fn record_copied(&mut self, value: &TypedExpr) {
        (self.copied_in_place).extend(Self::written_closures_of(value));
        let copied = Self::results_of(value);
        (self.copied_locals).extend(copied.into_iter().filter_map(TypedExpr::place_root));
    }

    fn written_closures_of(value: &TypedExpr) -> impl Iterator<Item = LambdaAddress> {
        (Self::results_of(value).into_iter()).filter_map(|result| match &result.kind {
            TypedExprKind::Fn(closure) => Some(LambdaAddress::of(closure)),
            _ => None,
        })
    }

    fn results_of(value: &TypedExpr) -> Vec<&TypedExpr> {
        match &value.kind {
            TypedExprKind::Control(control) => (control.results().into_iter())
                .flat_map(Self::results_of)
                .collect(),
            _ => vec![value],
        }
    }

    fn named_local(value: &TypedExpr) -> Option<ValueUse> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                Some(ValueUse::read(*binding, value.span))
            }
            _ => None,
        }
    }
}
