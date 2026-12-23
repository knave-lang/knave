use super::hidden_calls::HiddenCalls;
use super::slot_origin::SlotOrigin;
use super::type_slots::TypeSlots;
use crate::types::Type;

pub struct FunctionFlows<'t> {
    functions: Vec<FunctionFlow<'t>>,
    given_to_hidden_calls: Vec<SlotOrigin<'t>>,
}

#[derive(Default)]
struct FunctionFlow<'t> {
    taken: Vec<SlotOrigin<'t>>,
    given: Vec<SlotOrigin<'t>>,
}

impl<'t> FunctionFlows<'t> {
    pub fn of(parameters: &[&'t Type], slots: TypeSlots<'_>, hidden: &HiddenCalls<'_>) -> Self {
        let functions = (parameters.iter())
            .filter(|parameter| parameter.holds_function())
            .flat_map(|parameter| slots.of(parameter))
            .filter(|slot| matches!(slot.origin, SlotOrigin::Function(_)))
            .map(|slot| FunctionFlow::of(slot.origin, slots))
            .collect();
        let given_to_hidden_calls = (parameters.iter())
            .flat_map(|parameter| hidden.arguments_in(parameter))
            .flat_map(|argument| slots.of(argument))
            .map(|slot| slot.origin)
            .collect();
        Self {
            functions,
            given_to_hidden_calls,
        }
    }

    pub fn may_turn(
        &self,
        source: SlotOrigin<'t>,
        target: SlotOrigin<'t>,
        slots: TypeSlots<'_>,
    ) -> bool {
        if self.turn_nothing() && !matches!(source, SlotOrigin::Function(_)) {
            return false;
        }
        let given = self.given_from(source, slots);
        given.contains(&target)
            || self.given_to_hidden_calls.contains(&source)
            || FunctionFlow::share_an_origin(&given, &self.given_to_hidden_calls)
    }

    fn turn_nothing(&self) -> bool {
        self.functions.is_empty() && self.given_to_hidden_calls.is_empty()
    }

    fn given_from(&self, source: SlotOrigin<'t>, slots: TypeSlots<'_>) -> Vec<SlotOrigin<'t>> {
        let mut given = match source {
            SlotOrigin::Function(_) => FunctionFlow::of(source, slots).given,
            _ => Vec::new(),
        };
        let mut waiting: Vec<&FunctionFlow> = self.functions.iter().collect();
        loop {
            let (called, uncalled): (Vec<_>, Vec<_>) = (waiting.into_iter()).partition(|flow| {
                flow.taken.contains(&source) || FunctionFlow::share_an_origin(&flow.taken, &given)
            });
            if called.is_empty() {
                return given;
            }
            given.extend(called.iter().flat_map(|flow| &flow.given));
            waiting = uncalled;
        }
    }
}

impl<'t> FunctionFlow<'t> {
    fn of(function: SlotOrigin<'t>, slots: TypeSlots<'_>) -> Self {
        let mut flow = Self::default();
        flow.give(function, slots);
        flow
    }

    fn give(&mut self, origin: SlotOrigin<'t>, slots: TypeSlots<'_>) {
        self.given.push(origin);
        if let SlotOrigin::Function(Type::Function(_, parameters, result)) = origin {
            for slot in slots.of(result) {
                self.give(slot.origin, slots);
            }
            for slot in parameters.iter().flat_map(|parameter| slots.of(parameter)) {
                self.take(slot.origin, slots);
            }
        }
    }

    fn take(&mut self, origin: SlotOrigin<'t>, slots: TypeSlots<'_>) {
        std::mem::swap(&mut self.taken, &mut self.given);
        self.give(origin, slots);
        std::mem::swap(&mut self.taken, &mut self.given);
    }

    fn share_an_origin(one: &[SlotOrigin<'t>], other: &[SlotOrigin<'t>]) -> bool {
        one.iter().any(|origin| other.contains(origin))
    }
}
