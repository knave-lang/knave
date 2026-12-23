use super::slot::Slot;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};
use super::type_slots::TypeSlots;
use crate::types::{GenericId, Type, TypeLifetimes};

pub struct Signature<'t> {
    pub parameters: Vec<&'t Type>,
    pub result: &'t Type,
}

impl<'t> Signature<'t> {
    pub fn of(function: &'t Type) -> Option<Self> {
        match function {
            Type::Function(_, parameters, result) => Some(Self {
                parameters: parameters.iter().collect(),
                result,
            }),
            _ => None,
        }
    }
}

pub struct SignatureLinks<'t> {
    parameters: Vec<Vec<TypeSlot<'t>>>,
    result: Vec<TypeSlot<'t>>,
}

impl<'t> SignatureLinks<'t> {
    pub fn new(signature: &Signature<'t>, slots: TypeSlots<'_>) -> Self {
        Self {
            parameters: signature
                .parameters
                .iter()
                .map(|parameter| slots.of(parameter))
                .collect(),
            result: slots.of(signature.result),
        }
    }

    pub fn parameter_links(&self, position: usize) -> SlotLinks {
        let Some(sources) = self.parameters.get(position) else {
            return SlotLinks::everywhere();
        };
        let links: SlotLinks = sources
            .iter()
            .flat_map(|source| {
                self.result
                    .iter()
                    .flat_map(move |target| self.links_between(source, target, sources))
            })
            .collect();
        if links.is_empty() {
            SlotLinks::everywhere()
        } else {
            links
        }
    }

    fn links_between(
        &self,
        source: &TypeSlot<'t>,
        target: &TypeSlot<'t>,
        sources: &[TypeSlot<'t>],
    ) -> Vec<SlotMove> {
        match self.link(source, target) {
            Some(link) if Self::ends_on_a_reference(source, target) => std::iter::once(link)
                .chain(self.outlived_beneath(source, target, sources))
                .collect(),
            link => link.into_iter().collect(),
        }
    }

    fn ends_on_a_reference(source: &TypeSlot, target: &TypeSlot) -> bool {
        matches!(
            (source.origin, target.origin),
            (SlotOrigin::Lifetime(_), SlotOrigin::Lifetime(_))
        )
    }

    fn outlived_beneath(
        &self,
        source: &TypeSlot<'t>,
        target: &TypeSlot<'t>,
        sources: &[TypeSlot<'t>],
    ) -> Vec<SlotMove> {
        sources
            .iter()
            .filter(|held| Self::is_beneath(held, source))
            .filter(|held| !self.reaches_beneath(held, target))
            .map(|held| SlotMove::onto(Self::region(held), target.slot.path()))
            .collect()
    }

    fn is_beneath(held: &TypeSlot, reference: &TypeSlot) -> bool {
        held.slot != reference.slot
            && held
                .slot
                .within(Slot::beneath(reference.slot.path()))
                .is_some()
    }

    fn reaches_beneath(&self, held: &TypeSlot<'t>, target: &TypeSlot<'t>) -> bool {
        self.result
            .iter()
            .any(|other| Self::is_beneath(other, target) && self.link(held, other).is_some())
    }

    fn link(&self, source: &TypeSlot<'t>, target: &TypeSlot<'t>) -> Option<SlotMove> {
        match (source.origin, target.origin) {
            (_, SlotOrigin::Captures | SlotOrigin::Function(_)) => {
                Some(Self::scattered(source, target))
            }
            (SlotOrigin::Lifetime(held), SlotOrigin::Lifetime(kept)) => {
                (held == kept).then(|| Self::landing(source, target))
            }
            (SlotOrigin::Generic(held), SlotOrigin::Generic(kept)) if held == kept => {
                Some(Self::subtree(source, target))
            }
            (SlotOrigin::Generic(held), SlotOrigin::Generic(kept)) => self
                .a_function_turns(held, kept)
                .then(|| Self::scattered(source, target)),
            (SlotOrigin::Function(function), _) => {
                Self::returns(function, target).then(|| Self::scattered(source, target))
            }
            _ => None,
        }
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
        SlotMove::scattered(Self::region(source), target.slot.path())
    }

    fn region(source: &TypeSlot) -> Slot {
        match source.origin {
            SlotOrigin::Lifetime(_) => source.slot,
            _ => Slot::beneath(source.slot.path()),
        }
    }

    fn a_function_turns(&self, held: GenericId, kept: GenericId) -> bool {
        self.parameters
            .iter()
            .flatten()
            .filter_map(|slot| match slot.origin {
                SlotOrigin::Function(function) => Signature::of(function),
                _ => None,
            })
            .any(|function| {
                function.result.mentions(kept)
                    && function
                        .parameters
                        .iter()
                        .any(|parameter| parameter.mentions(held))
            })
    }

    fn returns(function: &Type, target: &TypeSlot) -> bool {
        let Some(Signature { result, .. }) = Signature::of(function) else {
            return false;
        };
        match target.origin {
            SlotOrigin::Generic(generic) => result.mentions(generic),
            SlotOrigin::Lifetime(lifetime) => TypeLifetimes::of(result).all().contains(&lifetime),
            SlotOrigin::Function(_) | SlotOrigin::Captures => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Signature, SignatureLinks};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::{Slot, SlotPath, SlotStep, TypeSlots};
    use crate::types::{Type, TypedExprKind, TypedLeaf};

    struct SignatureFixture {
        source: LambdaSource,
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
                Signature::of(self.function()).expect("the fixture names a function type");
            SignatureLinks::new(&signature, TypeSlots::new(program))
                .parameter_links(position)
                .carry(Self::slot(steps))
                .collect()
        }

        fn function(&self) -> &Type {
            let templates = self.source.program().template_borrows.inline();
            match &self.source.bound("f").kind {
                TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                    &templates
                        .signature(template)
                        .expect("the template has one type")
                        .body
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
    fn a_borrow_beneath_a_kept_reference_reaches_the_result_that_does_not_name_it() {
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
}
