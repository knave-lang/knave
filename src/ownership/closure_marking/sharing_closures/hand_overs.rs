use rustc_hash::{FxHashMap, FxHashSet};

use super::argument_runs::ArgumentRuns;
use super::closures_in_value::ClosuresInValue;
use crate::core::{ArgumentUse, BindingId};
use crate::ownership::closure_passes::ClosurePasses;
use crate::ownership::definitions::LocalDefinitions;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::{ClosureHandOvers, RepeatingPlace, ValueUse};
use crate::types::{
    OpaqueTypes, PassedCall, ReadUsage, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub struct HandOvers<'p> {
    passes: ClosurePasses<'p>,
    runs: ArgumentRuns<'p>,
    opaque: OpaqueTypes<'p>,
    taken: Vec<ValueUse>,
    repeated_locals: Vec<BindingId>,
    copied_in_place: FxHashSet<LambdaAddress>,
    made_in: FxHashMap<LambdaAddress, RepeatingPlace>,
    definitions: LocalDefinitions,
    place: Option<RepeatingPlace>,
}

impl<'p> HandOvers<'p> {
    pub fn within(lambda: &TypedLambda, program: &'p TypedProgram) -> Self {
        let mut found = Self {
            passes: ClosurePasses::new(program),
            runs: ArgumentRuns::new(program),
            opaque: OpaqueTypes::new(program.declarations.types().rust_types()),
            taken: Vec::new(),
            repeated_locals: Vec::new(),
            copied_in_place: FxHashSet::default(),
            made_in: FxHashMap::default(),
            definitions: LocalDefinitions::default(),
            place: None,
        };
        for (binder, value) in lambda.body.let_bindings() {
            found.passes.record(binder.binding, value);
        }
        found.take_each(lambda.body.expressions());
        found
    }

    pub fn of_a_borrowing(&self, closure: &TypedLambda) -> ClosureHandOvers {
        ClosureHandOvers {
            unreported: self.taken.clone(),
            ..self.of_an_owning(closure)
        }
    }

    pub fn of_an_owning(&self, closure: &TypedLambda) -> ClosureHandOvers {
        ClosureHandOvers {
            unreported: Vec::new(),
            repeated_locals: self.repeated_locals.clone(),
            is_copied_in_place: (self.copied_in_place).contains(&LambdaAddress::of(closure)),
            made_in: self.made_in.get(&LambdaAddress::of(closure)).cloned(),
        }
    }

    fn take_each<'e>(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        values.into_iter().for_each(|value| self.take(value));
    }

    fn take(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Borrow(_, place) | TypedExprKind::Deref(place) => self.lend(place),
            TypedExprKind::Struct(TypedStructExpr::Field(holder, _)) => {
                self.take_part(value, holder)
            }
            TypedExprKind::Fn(closure) => self.make(closure),
            _ => match (Self::named_local(value), PassedCall::of(value)) {
                (Some(local), _) => self.take_local(local),
                (_, Some(call)) => self.call(&call),
                _ => self.take_each(value.children()),
            },
        }
    }

    fn take_part(&mut self, part: &TypedExpr, holder: &TypedExpr) {
        match part.place_root() {
            Some(root) if part.ty.holds_function() => {
                self.take_local(ValueUse::read(root, part.span))
            }
            _ => self.lend(holder),
        }
    }

    fn take_local(&mut self, local: ValueUse) {
        if self.is_from_outside_the_place(local.binding) {
            self.repeated_locals.push(local.binding);
        } else {
            self.taken.push(local);
        }
    }

    fn is_from_outside_the_place(&self, local: BindingId) -> bool {
        (self.place.as_ref()).is_some_and(|place| !place.binds(local))
    }

    fn make(&mut self, closure: &TypedLambda) {
        self.record_place_of(closure);
        let body = RepeatingPlace::ClosureBody(self.definitions.of(closure));
        self.inside(body, |search| search.take_each(closure.body.expressions()));
    }

    fn run_in_place(&mut self, closure: &TypedLambda) {
        self.take_each(closure.body.expressions());
    }

    fn record_place_of(&mut self, closure: &TypedLambda) {
        if let Some(place) = &self.place {
            (self.made_in).insert(LambdaAddress::of(closure), place.clone());
        }
    }

    fn inside(&mut self, place: RepeatingPlace, search: impl FnOnce(&mut Self)) {
        let around = self.place.replace(place);
        search(self);
        self.place = around;
    }

    fn call(&mut self, call: &PassedCall<'_>) {
        match &call.callee.kind {
            TypedExprKind::Fn(immediate) => self.run_in_place(immediate),
            _ => self.lend(call.callee),
        }
        for position in 0..call.arguments.len() {
            let value = &call.arguments[position].value;
            let may_evaluate_again =
                self.runs.may_evaluate_again(call, position) && Self::named_local(value).is_none();
            if may_evaluate_again {
                let argument = RepeatingPlace::TemplateArgument(self.definitions.within(value));
                self.inside(argument, |search| search.argument(call, position));
            } else {
                self.argument(call, position);
            }
        }
    }

    fn argument(&mut self, call: &PassedCall<'_>, position: usize) {
        let argument = &call.arguments[position];
        if ReadUsage::of_argument(argument) == ReadUsage::Borrow {
            self.lend(&argument.value);
        } else if let TypedExprKind::Fn(closure) = &argument.value.kind
            && self.runs.run_a_closure_once(call, position)
        {
            self.record_place_of(closure);
            self.run_in_place(closure);
        } else {
            self.pass(&argument.value, self.passes.use_of(call.callee, position));
        }
    }

    fn pass(&mut self, value: &TypedExpr, used: ArgumentUse) {
        match used {
            ArgumentUse::Lent => self.lend(value),
            ArgumentUse::Unknown if self.opaque.occur_in(&value.ty) => self.lend(value),
            ArgumentUse::Unknown | ArgumentUse::Cloned => self.clone_each(value),
            ArgumentUse::Taken => self.take(value),
            ArgumentUse::TakenAgain => self.take_again(value),
        }
    }

    fn lend(&mut self, value: &TypedExpr) {
        if value.place_root().is_none() {
            self.take(value);
        }
    }

    fn clone_each(&mut self, value: &TypedExpr) {
        self.record_copied(value);
        self.lend(value);
    }

    fn take_again(&mut self, value: &TypedExpr) {
        self.record_copied(value);
        self.take(value);
    }

    fn record_copied(&mut self, value: &TypedExpr) {
        let copied = ClosuresInValue::of(value);
        self.copied_in_place.extend(copied.written());
        self.repeated_locals.extend(copied.holding_locals());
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
