use std::cell::OnceCell;

use super::function_flows::FunctionFlows;
use super::function_links::{FlowSource, PassedFunctions};
use super::known_flows::KnownFlows;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};
use super::type_slots::TypeSlots;
use crate::types::{Lifetime, Type};

pub struct Signature<'t> {
    pub parameters: Vec<&'t Type>,
    pub result: &'t Type,
    pub elided: ElidedLifetimes,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ElidedLifetimes {
    AreOne,
    MatchByDepth,
}

impl<'t> Signature<'t> {
    pub fn of_template(function: &'t Type) -> Option<Self> {
        match function {
            Type::Function(_, parameters, result) => Some(Self {
                parameters: parameters.iter().collect(),
                result,
                elided: ElidedLifetimes::MatchByDepth,
            }),
            _ => None,
        }
    }
}

pub struct SignatureLinks<'t, 'p> {
    slots: TypeSlots<'p>,
    parameters: Vec<&'t Type>,
    result: Vec<TypeSlot<'t>>,
    elided: ElidedLifetimes,
    functions: OnceCell<FunctionFlows<'t>>,
    known: Option<KnownFlows<'t>>,
}

impl<'t, 'p> SignatureLinks<'t, 'p> {
    pub fn new(signature: &Signature<'t>, slots: TypeSlots<'p>) -> Self {
        Self {
            slots,
            parameters: signature.parameters.clone(),
            result: slots.of(signature.result),
            elided: signature.elided,
            functions: OnceCell::new(),
            known: None,
        }
    }

    pub fn through(self, passed: &PassedFunctions) -> Self {
        let known = KnownFlows::of(&self.parameters, passed, self.slots);
        Self {
            known: Some(known),
            ..self
        }
    }

    pub fn links_from(&self, source: FlowSource) -> SlotLinks {
        match source {
            FlowSource::Argument(position) => self.parameter_links(position),
            FlowSource::ResultOfFunction(position) => self.function_result_links(position),
        }
    }

    fn function_result_links(&self, position: usize) -> SlotLinks {
        let (Some(known), Some(Type::Function(_, _, result))) =
            (&self.known, self.parameters.get(position))
        else {
            return SlotLinks::everywhere();
        };
        let given = self.slots.of(result);
        (self.result.iter())
            .map(|target| known.links_from_a_result(&given, target))
            .fold(SlotLinks::default(), SlotLinks::merged)
    }

    pub fn parameter_links(&self, position: usize) -> SlotLinks {
        let Some(parameter) = self.parameters.get(position) else {
            return SlotLinks::everywhere();
        };
        let sources = &self.slots.of(parameter);
        let mut links = SlotLinks::default();
        for source in sources {
            for target in &self.result {
                self.add_links_between(source, target, (sources, &mut links));
                if let Some(known) = &self.known {
                    links.extend(known.links(source, target).moves());
                }
            }
        }
        if links.is_empty() && self.known.is_none() {
            SlotLinks::everywhere()
        } else {
            links
        }
    }

    pub fn leave_out(&self, position: usize) -> bool {
        self.parameters.get(position).is_some_and(|parameter| {
            let sources = self.slots.of(parameter);
            !(sources.iter()).any(|source| self.may_reach_the_result(source))
        })
    }

    fn may_reach_the_result(&self, source: &TypeSlot<'t>) -> bool {
        (self.result.iter()).any(|target| {
            if self.share_an_inferred_lifetime(source, target) {
                self.may_be_turned(source, target)
            } else {
                self.link(source, target).is_some()
            }
        })
    }

    fn share_an_inferred_lifetime(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> bool {
        let elided = SlotOrigin::Lifetime(Lifetime::Elided);
        self.elided == ElidedLifetimes::AreOne && [source.origin, target.origin] == [elided; 2]
    }

    pub fn tie_only_part_of(&self, position: usize) -> bool {
        self.parameters.get(position).is_some_and(|parameter| {
            let parts = self.named_parts_of(parameter);
            let is_tied = |part| self.result.iter().any(|kept| kept.origin == part);
            parts.iter().any(|part| *part != parts[0]) && !parts.into_iter().all(is_tied)
        })
    }

    fn named_parts_of(&self, parameter: &'t Type) -> Vec<SlotOrigin<'t>> {
        let origins = self.slots.of(parameter).into_iter().map(|held| held.origin);
        origins.filter(SlotOrigin::is_named).collect()
    }

    fn add_links_between(
        &self,
        source: &TypeSlot<'t>,
        target: &TypeSlot<'t>,
        (sources, links): (&[TypeSlot<'t>], &mut SlotLinks),
    ) {
        let Some(link) = self.link(source, target) else {
            return;
        };
        links.extend([link]);
        if Self::ends_on_a_reference(source, target) {
            links.extend(Self::outlived_beneath(source, target, sources));
        }
    }

    fn ends_on_a_reference(source: &TypeSlot, target: &TypeSlot) -> bool {
        matches!(
            (source.origin, target.origin),
            (SlotOrigin::Lifetime(_), SlotOrigin::Lifetime(_))
        )
    }

    fn outlived_beneath<'s>(
        source: &'s TypeSlot<'t>,
        target: &'s TypeSlot<'t>,
        sources: &'s [TypeSlot<'t>],
    ) -> impl Iterator<Item = SlotMove> + 's {
        sources
            .iter()
            .filter(|held| held.is_beneath(source))
            .map(|held| SlotMove::onto(held.region(), target.slot.path()))
    }

    fn link(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> Option<SlotMove> {
        match (source.origin, target.origin) {
            (_, SlotOrigin::Captures | SlotOrigin::Function(_)) => {
                Some(Self::scattered(source, target))
            }
            (SlotOrigin::Lifetime(held), SlotOrigin::Lifetime(kept))
                if held == kept && self.may_be_one(source, target) =>
            {
                Some(Self::landing(source, target))
            }
            (SlotOrigin::Generic(held), SlotOrigin::Generic(kept)) if held == kept => {
                Some(Self::subtree(source, target))
            }
            _ if self.known.is_some() => None,
            _ => (self.may_be_turned(source, target)).then(|| Self::scattered(source, target)),
        }
    }

    fn may_be_turned(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> bool {
        (self.functions()).may_turn(source.origin, target.origin, self.slots)
    }

    fn functions(&self) -> &FunctionFlows<'t> {
        self.functions
            .get_or_init(|| FunctionFlows::of(&self.parameters, self.slots))
    }

    fn may_be_one(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> bool {
        let depth = source.slot.path().references();
        self.elided == ElidedLifetimes::AreOne
            || source.origin != SlotOrigin::Lifetime(Lifetime::Elided)
            || target.slot.path().references() == depth
            || !self.result.iter().any(|other| {
                other.origin == source.origin && other.slot.path().references() == depth
            })
    }

    fn landing(source: &TypeSlot, target: &TypeSlot) -> SlotMove {
        if target.slot.is_exact() {
            SlotMove::onto(source.slot, target.slot.path())
        } else {
            Self::scattered(source, target)
        }
    }

    fn subtree(source: &TypeSlot, target: &TypeSlot) -> SlotMove {
        if source.slot.is_exact() && target.slot.is_exact() {
            SlotMove::subtree(source.slot.path(), target.slot.path())
        } else {
            Self::scattered(source, target)
        }
    }

    fn scattered(source: &TypeSlot, target: &TypeSlot) -> SlotMove {
        SlotMove::scattered(source.region(), target.slot.path())
    }
}

#[cfg(test)]
mod tests {
    use super::{ElidedLifetimes, Signature, SignatureLinks};
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::type_slots::TypeSlots;
    use crate::ownership::loan_slots::{Slot, SlotPath, SlotStep};
    use crate::types::{ClosureKind, GenericId, Lifetime, Type, TypedExprKind, TypedLeaf};

    struct SignatureFixture {
        source: LambdaSource,
    }

    struct BuiltSignature {
        parameters: Vec<Type>,
        result: Type,
    }

    impl BuiltSignature {
        fn borrow(referent: Type) -> Type {
            Type::Ref(Lifetime::Elided, Box::new(referent))
        }

        fn text() -> Type {
            Type::unit()
        }

        fn holding(parts: Vec<Type>) -> Type {
            Type::Named(BindingId::from_index(0), parts)
        }

        fn generics() -> [Type; 4] {
            [0, 1, 2, 3].map(|index| Type::Generic(GenericId::new(index)))
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn lent_for(lifetime: u32) -> Type {
            let written = Lifetime::Written(BindingId::from_index(lifetime));
            Type::Ref(written, Box::new(Self::text()))
        }

        fn left_out(&self, elided: ElidedLifetimes) -> Vec<usize> {
            self.positions(elided, |links, position| links.leave_out(position))
        }

        fn tied_in_part(&self) -> Vec<usize> {
            self.positions(ElidedLifetimes::AreOne, |links, position| {
                links.tie_only_part_of(position)
            })
        }

        fn positions(
            &self,
            elided: ElidedLifetimes,
            include: impl Fn(&SignatureLinks<'_, '_>, usize) -> bool,
        ) -> Vec<usize> {
            let source = LambdaSource::new("(defn main ())");
            let signature = Signature {
                parameters: self.parameters.iter().collect(),
                result: &self.result,
                elided,
            };
            let links = SignatureLinks::new(&signature, TypeSlots::new(source.program()));
            (0..=self.parameters.len())
                .filter(|position| include(&links, *position))
                .collect()
        }

        fn paths_from(&self, half: SlotStep) -> Vec<SlotPath> {
            let carried = self.carried_from(0, &[half]);
            carried.into_iter().map(Slot::path).collect()
        }

        fn carried_from(&self, position: usize, steps: &[SlotStep]) -> Vec<Slot> {
            let source = LambdaSource::new("(defn main ())");
            let signature = Signature {
                parameters: self.parameters.iter().collect(),
                result: &self.result,
                elided: ElidedLifetimes::MatchByDepth,
            };
            SignatureLinks::new(&signature, TypeSlots::new(source.program()))
                .parameter_links(position)
                .carry(SignatureFixture::slot(steps))
                .collect()
        }
    }

    impl SignatureFixture {
        const FIRST: SlotStep = SlotStep::Argument(0);
        const SECOND: SlotStep = SlotStep::Argument(1);

        fn typed(signature: &str) -> Self {
            let text = format!("(defn main ()\n  (local f (rust \"held({{0}})\" {signature})))");
            Self {
                source: LambdaSource::new(&text),
            }
        }

        fn carried(&self, steps: &[SlotStep]) -> Vec<Slot> {
            self.carried_from(0, steps)
        }

        fn carried_from(&self, position: usize, steps: &[SlotStep]) -> Vec<Slot> {
            let program = self.source.program();
            let signature =
                Signature::of_template(self.function()).expect("the fixture names a function type");
            SignatureLinks::new(&signature, TypeSlots::new(program))
                .parameter_links(position)
                .carry(Self::slot(steps))
                .collect()
        }

        fn function(&self) -> &Type {
            let templates = self.source.program().templates.borrows.inline();
            match &self.source.bound("f").kind {
                TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                    let [scheme] = templates.signatures(template) else {
                        panic!("the template has one type");
                    };
                    &scheme.body
                }
                _ => panic!("`f` is a template"),
            }
        }

        fn slot(steps: &[SlotStep]) -> Slot {
            steps
                .iter()
                .fold(Slot::exact(SlotPath::TOP), |slot, step| slot.step(*step))
        }
    }

    #[test]
    fn a_result_of_one_half_takes_the_loans_of_that_half() {
        let second = SignatureFixture::typed(
            "(where ('a 'b) (fn ((pair (ref 'a str) (ref 'b str))) (ref 'b str)))",
        );
        assert_eq!(second.carried(&[SignatureFixture::FIRST]), []);
        assert_eq!(second.carried(&[SignatureFixture::SECOND]), [Slot::TOP]);
    }

    #[test]
    fn a_result_that_swaps_the_halves_takes_each_loan_to_the_other_half() {
        let swapped = SignatureFixture::typed(
            "(where ('a 'b) (fn ((pair (ref 'a str) (ref 'b str))) (pair (ref 'b str) (ref 'a str))))",
        );
        let first = [SignatureFixture::FIRST];
        let second = [SignatureFixture::SECOND];
        assert_eq!(swapped.carried(&first), [SignatureFixture::slot(&second)]);
        assert_eq!(swapped.carried(&second), [SignatureFixture::slot(&first)]);
    }

    #[test]
    fn a_chain_of_functions_takes_a_borrow_to_what_the_last_one_gives() {
        let [held, turned, kept, beside] = BuiltSignature::generics();
        let signature = BuiltSignature {
            parameters: vec![
                BuiltSignature::holding(vec![held.clone(), beside.clone()]),
                BuiltSignature::function(vec![turned.clone()], kept.clone()),
                BuiltSignature::function(vec![held], turned),
            ],
            result: BuiltSignature::holding(vec![kept, beside]),
        };
        for half in [SignatureFixture::FIRST, SignatureFixture::SECOND] {
            assert_eq!(
                signature.paths_from(half),
                [SignatureFixture::slot(&[half]).path()]
            );
        }
    }

    #[test]
    fn a_function_hands_what_it_takes_to_the_function_it_takes() {
        let [held, turned, kept, beside] = BuiltSignature::generics();
        let callback = BuiltSignature::function(vec![turned.clone()], BuiltSignature::text());
        let signature = BuiltSignature {
            parameters: vec![
                BuiltSignature::holding(vec![held.clone(), beside.clone()]),
                BuiltSignature::function(vec![held, callback], BuiltSignature::text()),
                BuiltSignature::function(vec![turned], kept.clone()),
            ],
            result: BuiltSignature::holding(vec![kept, beside]),
        };
        for half in [SignatureFixture::FIRST, SignatureFixture::SECOND] {
            assert_eq!(
                signature.paths_from(half),
                [SignatureFixture::slot(&[half]).path()]
            );
        }
    }

    #[test]
    fn a_kept_reference_keeps_each_borrow_beneath_it() {
        let read = SignatureFixture::typed(
            "(where ('a 'b) (fn ((ref 'a (pair (ref 'b str) i64))) (ref 'a i64)))",
        );
        let held = [SlotStep::Referent, SignatureFixture::FIRST];
        assert_eq!(read.carried(&held), [Slot::TOP]);
    }

    #[test]
    fn a_parameter_the_result_does_not_name_lends_every_part() {
        let unlinked = SignatureFixture::typed(
            "(where ('a 'b) (fn ((ref 'a str) (ref 'b str)) (ref 'b str)))",
        );
        assert_eq!(unlinked.carried_from(0, &[]), [Slot::ANYWHERE]);
        assert_eq!(unlinked.carried_from(2, &[]), [Slot::ANYWHERE]);
    }

    #[test]
    fn a_result_leaves_out_an_argument_whose_lifetime_it_does_not_name() {
        let signature = BuiltSignature {
            parameters: vec![BuiltSignature::lent_for(1), BuiltSignature::lent_for(2)],
            result: BuiltSignature::lent_for(1),
        };
        assert_eq!(signature.left_out(ElidedLifetimes::MatchByDepth), [1]);
    }

    #[test]
    fn an_unwritten_lifetime_is_left_out_only_where_it_is_inferred() {
        let signature = BuiltSignature {
            parameters: vec![BuiltSignature::borrow(BuiltSignature::text())],
            result: BuiltSignature::borrow(BuiltSignature::text()),
        };
        let written = signature.left_out(ElidedLifetimes::MatchByDepth);
        assert_eq!(signature.left_out(ElidedLifetimes::AreOne), [0]);
        assert!(written.is_empty());
    }

    #[test]
    fn a_result_takes_an_argument_through_a_type_variable_or_a_function() {
        let [taken, given, beside, unused] = BuiltSignature::generics();
        let signature = BuiltSignature {
            parameters: vec![
                BuiltSignature::holding(vec![given.clone(), beside]),
                taken.clone(),
                BuiltSignature::function(vec![taken], given.clone()),
                unused,
            ],
            result: given,
        };
        assert_eq!(signature.left_out(ElidedLifetimes::AreOne), [3]);
    }

    #[test]
    fn a_result_of_one_named_part_ties_only_part_of_its_argument() {
        let [first, second] = [1, 2].map(BuiltSignature::lent_for);
        let halves = BuiltSignature::holding(vec![first.clone(), second.clone()]);
        let one_half = BuiltSignature {
            parameters: vec![halves.clone(), first],
            result: second,
        };
        let both_halves = BuiltSignature {
            parameters: vec![halves.clone()],
            result: halves,
        };
        assert_eq!(one_half.tied_in_part(), [0]);
        assert!(both_halves.tied_in_part().is_empty());
    }

    #[test]
    fn a_result_of_two_named_parts_ties_only_part_of_three() {
        let parts = [1, 2, 3].map(BuiltSignature::lent_for);
        let signature = BuiltSignature {
            result: BuiltSignature::holding(parts[..2].to_vec()),
            parameters: vec![BuiltSignature::holding(parts.to_vec())],
        };
        assert_eq!(signature.tied_in_part(), [0]);
    }

    #[test]
    fn a_type_variable_names_a_part() {
        let [kept, dropped, ..] = BuiltSignature::generics();
        let signature = BuiltSignature {
            parameters: vec![BuiltSignature::holding(vec![kept.clone(), dropped])],
            result: kept,
        };
        assert_eq!(signature.tied_in_part(), [0]);
    }

    #[test]
    fn a_result_that_hides_what_it_holds_takes_every_loan_at_an_unknown_slot() {
        let iterator = SignatureFixture::typed(
            "(where ('a 'b) (fn ((pair (ref 'a str) (ref 'b str))) (iterator (ref 'a str))))",
        );
        let hidden = SignatureFixture::slot(&[SlotStep::Unnamed]);
        let captured = Slot::beneath(hidden.path());
        for half in [SignatureFixture::FIRST, SignatureFixture::SECOND] {
            assert!(iterator.carried(&[half]).contains(&captured), "{half:?}");
        }
    }

    #[test]
    fn unnamed_borrows_link_at_the_same_depth_and_onto_the_references_above() {
        let text_borrow = BuiltSignature::borrow(BuiltSignature::text());
        let read = BuiltSignature {
            parameters: vec![BuiltSignature::borrow(BuiltSignature::holding(vec![
                text_borrow.clone(),
            ]))],
            result: BuiltSignature::borrow(text_borrow),
        };
        let item = [SlotStep::Referent, SignatureFixture::FIRST];
        let within = SignatureFixture::slot(&[SlotStep::Referent]);
        assert_eq!(read.carried_from(0, &[]), [Slot::TOP]);
        assert_eq!(read.carried_from(0, &item), [Slot::TOP, within]);
    }

    #[test]
    fn an_unnamed_borrow_deeper_than_the_result_links_to_the_result_s_own() {
        let text_borrow = BuiltSignature::borrow(BuiltSignature::text());
        let read = BuiltSignature {
            parameters: vec![BuiltSignature::borrow(BuiltSignature::holding(vec![
                text_borrow.clone(),
            ]))],
            result: text_borrow,
        };
        let item = [SlotStep::Referent, SignatureFixture::FIRST];
        assert!(read.carried_from(0, &item).contains(&Slot::TOP));
    }

    #[test]
    fn a_function_parameter_links_what_it_takes_to_what_it_returns() {
        let [taken, returned, beside] = [0, 1, 2].map(GenericId::new).map(Type::Generic);
        let mapped = BuiltSignature {
            parameters: vec![
                BuiltSignature::holding(vec![taken.clone(), beside.clone()]),
                Type::Function(ClosureKind::Fn, vec![taken], Box::new(returned.clone())),
            ],
            result: BuiltSignature::holding(vec![returned, beside]),
        };
        let first = [SignatureFixture::FIRST];
        let second = [SignatureFixture::SECOND];
        let turned = Slot::beneath(SignatureFixture::slot(&first).path());
        assert_eq!(mapped.carried_from(0, &first), [turned]);
        assert_eq!(
            mapped.carried_from(0, &second),
            [SignatureFixture::slot(&second)]
        );
        assert_eq!(mapped.carried_from(1, &[]), [turned]);
    }
}
