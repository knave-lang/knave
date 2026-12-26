use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::field_values::FieldValues;
use super::followed_calls::FollowedCalls;
use super::passed_part::PassedPart;
use super::value_part::{PartStep, ValuePart};
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::returned_values::ReturnedValues;
use crate::types::typed::{
    TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct YieldedClosures<'p> {
    program: &'p TypedProgram,
    fields: FieldValues<'p>,
    followed: FollowedCalls<'p>,
}

impl<'p> YieldedClosures<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            fields: FieldValues::new(program),
            followed: FollowedCalls::default(),
        }
    }

    pub(super) fn by(&self, yielding: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        let chosen = self.chosen_by(yielding);
        let yielded =
            (chosen.iter()).flat_map(|chosen| self.by_chosen(&chosen.with_part_of_its_type()));
        Self::distinct(yielded)
    }

    fn chosen_by(&self, value: &ScopedValue<'p>) -> Vec<ScopedValue<'p>> {
        let chosen = ReturnedValues::new(self.program).of_value(value.value);
        (chosen.into_iter())
            .map(|chosen| ScopedValue {
                value: chosen,
                part: value.part.clone(),
                scope: Rc::clone(&value.scope),
            })
            .collect()
    }

    fn distinct(yielded: impl Iterator<Item = ScopedClosure<'p>>) -> Vec<ScopedClosure<'p>> {
        yielded.fold(Vec::new(), |mut distinct, closure| {
            if !distinct.iter().any(|found| closure.is_same(found)) {
                distinct.push(closure);
            }
            distinct
        })
    }

    fn by_chosen(&self, chosen: &ScopedValue<'p>) -> Vec<ScopedClosure<'p>> {
        let ScopedValue { value, part, scope } = chosen;
        match &value.kind {
            TypedExprKind::Fn(_) => ScopedClosure::written_as(value, scope)
                .into_iter()
                .collect(),
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => {
                (chosen.bound_value()).map_or_else(Vec::new, |bound| self.by(&bound))
            }
            TypedExprKind::Variant(variant, payloads, order) => {
                let payloads = order.in_field_order(payloads).into_iter();
                let payloads = payloads.map(|payload| ScopedValue::whole(payload, scope));
                self.by_parts(*variant, payloads.collect(), part)
            }
            TypedExprKind::Struct(structure) => self.by_struct(structure, chosen),
            TypedExprKind::Call(callee, arguments) => self.by_call(callee, arguments, chosen),
            TypedExprKind::Borrow(_, inner) => self.by_each([&**inner], chosen),
            TypedExprKind::Try { value: tried, .. } => {
                self.by_each([&**tried], &chosen.within_a_holder())
            }
            TypedExprKind::Assoc(base, _, item) => self.by_each([&**base, &**item], chosen),
            _ => Vec::new(),
        }
    }

    fn by_struct(
        &self,
        structure: &'p TypedStructExpr,
        chosen: &ScopedValue<'p>,
    ) -> Vec<ScopedClosure<'p>> {
        let ScopedValue { part, scope, .. } = chosen;
        match structure {
            TypedStructExpr::New(structure, written) => {
                let fields = self.fields.built(*structure, written, scope);
                self.by_parts(*structure, fields, part)
            }
            TypedStructExpr::Update(structure, base, written) => {
                let base = ScopedValue::whole(base, scope);
                let fields = self.fields.updated(&base, *structure, written);
                self.by_parts(*structure, fields, part)
            }
            TypedStructExpr::Field(owner, label) => (self.fields.part_read(&owner.ty, label))
                .map_or_else(Vec::new, |field| {
                    self.by(&ScopedValue::whole(owner, scope).with_part(field.of_part(part)))
                }),
        }
    }

    fn by_parts(
        &self,
        holder: BindingId,
        parts: Vec<ScopedValue<'p>>,
        read: &ValuePart,
    ) -> Vec<ScopedClosure<'p>> {
        let read_values = match read.split_outermost() {
            Some((PartStep::Held(owner, position), inner)) if *owner == holder => {
                Self::parts_of(parts.get(*position), &inner)
            }
            Some((PartStep::Held(..), _)) => Vec::new(),
            Some((PartStep::Inside(_), _)) | None => Self::parts_of(&parts, read),
        };
        (read_values.iter())
            .flat_map(|value| self.by(value))
            .collect()
    }

    fn parts_of<'v>(
        values: impl IntoIterator<Item = &'v ScopedValue<'p>>,
        part: &ValuePart,
    ) -> Vec<ScopedValue<'p>>
    where
        'p: 'v,
    {
        (values.into_iter())
            .map(|value| value.with_part(value.part.of_part(part)))
            .collect()
    }

    fn by_each(
        &self,
        values: impl IntoIterator<Item = &'p TypedExpr>,
        read: &ScopedValue<'p>,
    ) -> Vec<ScopedClosure<'p>> {
        (values.into_iter())
            .map(|value| ScopedValue::whole(value, &read.scope).with_part(read.part.clone()))
            .flat_map(|value| self.by(&value))
            .collect()
    }

    fn by_call(
        &self,
        callee: &'p TypedExpr,
        arguments: &'p [TypedArgument],
        call: &ScopedValue<'p>,
    ) -> Vec<ScopedClosure<'p>> {
        if !call.may_hold_a_closure() {
            return Vec::new();
        }
        let entered = self.entered_by(callee, arguments, &call.scope);
        if entered.is_empty() {
            let passed = call.with_part(self.part_passed_through(callee, call));
            return self.by_each(arguments.iter().map(|argument| &argument.value), &passed);
        }
        (entered.into_iter())
            .flat_map(|entered| self.by_result(entered, &call.part))
            .collect()
    }

    fn part_passed_through(&self, callee: &TypedExpr, call: &ScopedValue<'p>) -> ValuePart {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                let instantiated = call.scope.in_reader_types(&callee.ty);
                (ProgramDefinitions::new(self.program).find(*function))
                    .and_then(|function| PassedPart::through(self.program, function, &instantiated))
                    .map_or_else(ValuePart::default, |passed| passed.behind(&call.part))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template))
                if PassedPart::keeps_each_argument_whole(template) =>
            {
                call.part.sought_inside()
            }
            _ => ValuePart::default(),
        }
    }

    fn entered_by(
        &self,
        callee: &'p TypedExpr,
        arguments: &'p [TypedArgument],
        caller: &Rc<CallScope<'p>>,
    ) -> Vec<Rc<CallScope<'p>>> {
        let passed: Vec<ScopedValue<'p>> = (arguments.iter())
            .map(|argument| self.source_of(ScopedValue::whole(&argument.value, caller)))
            .collect();
        (self.called_by(callee, caller).iter())
            .filter_map(|called| called.called_with(passed.clone(), caller))
            .collect()
    }

    fn source_of(&self, passed: ScopedValue<'p>) -> ScopedValue<'p> {
        if passed.is_a_function()
            && let [only] = self.by(&passed).as_slice()
        {
            return only.as_value();
        }
        self.behind_locals(passed)
    }

    fn behind_locals(&self, read: ScopedValue<'p>) -> ScopedValue<'p> {
        match self.chosen_by(&read).as_slice() {
            [only] => {
                (only.bound_value()).map_or_else(|| only.clone(), |bound| self.behind_locals(bound))
            }
            _ => read,
        }
    }

    fn by_result(&self, entered: Rc<CallScope<'p>>, part: &ValuePart) -> Vec<ScopedClosure<'p>> {
        if let Some(yielded) = self.followed.yielded_by(&entered, part) {
            return yielded;
        }
        let yielded = (entered.result())
            .map_or_else(Vec::new, |result| self.by(&result.with_part(part.clone())));
        (self.followed).record(entered, part.clone(), yielded.clone());
        yielded
    }

    fn called_by(
        &self,
        callee: &'p TypedExpr,
        scope: &Rc<CallScope<'p>>,
    ) -> Vec<ScopedClosure<'p>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                (self.definition_called(*function, callee, scope).into_iter()).collect()
            }
            _ => self.by(&ScopedValue::whole(callee, scope)),
        }
    }

    fn definition_called(
        &self,
        function: BindingId,
        callee: &TypedExpr,
        scope: &Rc<CallScope<'p>>,
    ) -> Option<ScopedClosure<'p>> {
        let definition = ProgramDefinitions::new(self.program).find(function)?;
        ScopedClosure::written_as(&definition.value, &scope.of_called(definition, &callee.ty))
    }
}

#[cfg(test)]
mod tests {
    use super::YieldedClosures;
    use crate::types::owners::moving_owners::call_scope::{CallScope, ScopedValue};
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct ChainFixture {
        program: TypedProgramFixture,
    }

    impl ChainFixture {
        const LINKS: usize = 20;

        fn passing(argument: &str) -> Self {
            let links: String = (1..=Self::LINKS)
                .map(|link| {
                    let next = format!("(link-{} {argument})", link - 1);
                    format!("(defn link-{link} (x) (if (> (len (vec 1)) 0) {next} {next}))")
                })
                .collect();
            let last = Self::LINKS;
            Self {
                program: TypedProgramFixture::new(&format!(
                    "(defn link-0 (x) x)
                    {links}
                    (defn chained () (local g (link-{last} (fn () 1))) (g))
                    (defn main ())"
                )),
            }
        }

        fn calls_and_closures(&self) -> (usize, usize) {
            let closures = YieldedClosures::new(self.program.program());
            let scope = CallScope::of(self.program.definition("chained"));
            let chained = ScopedValue::whole(self.program.last_let_value("chained"), &scope);
            let yielded = closures.by(&chained).len();
            (closures.followed.count(), yielded)
        }
    }

    #[test]
    fn each_function_of_a_chain_with_two_equal_calls_is_followed_once() {
        for argument in ["x", "(do x)", "(unwrap (some x))"] {
            let followed = ChainFixture::passing(argument).calls_and_closures();
            assert_eq!(followed, (ChainFixture::LINKS + 1, 1), "{argument}");
        }
    }
}
