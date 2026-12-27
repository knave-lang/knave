use super::access::{Access, Borrowing, Move, Possible};
use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::moved_part::MovedPart;
use super::moving::Moving;
use super::passed_holdings::PassedHoldings;
use super::place_access::PlaceAccess;
use super::stored_references::StoredReferences;
use super::value_target::ValueTarget;
use crate::core::{OperandUse, ReferenceKind};
use crate::source::Span;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument};

pub trait Passing {
    fn reaches_the_emitted_rust(&self) -> bool {
        true
    }

    fn takes_the_place(&self) -> bool;

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings;
}

pub struct PassedArgument<'a> {
    argument: &'a TypedArgument,
    held: Holdings,
    stored: &'a StoredReferences<'a>,
}

pub struct Lends {
    kind: &'static dyn LoanKind,
}

pub struct Moves {
    access: &'static dyn Access,
}

pub struct Touches {
    access: &'static dyn Access,
}

pub struct Stays;

pub struct Receiver<'a> {
    pub parameter: Option<&'a Type>,
    pub target: ValueTarget<'a>,
}

pub struct Copies;

pub struct Holds;

pub struct Collapses;

impl Lends {
    const SHARED: Self = Self { kind: &SharedLoan };
    const MUTABLE: Self = Self { kind: &MutableLoan };
}

impl Moves {
    const SURELY: Self = Self { access: &Move };
    const POSSIBLY: Self = Self {
        access: &Possible::MOVE,
    };
}

impl Touches {
    const READ: Self = Self { access: &Borrowing };
    const KEPT_VALUE: Self = Self {
        access: &Possible::MOVE,
    };
    const KEPT_REFERENCE: Self = Self {
        access: &Possible::CHANGE,
    };
}

impl dyn Passing {
    pub fn of(
        argument: &TypedArgument,
        receiver: &Receiver<'_>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        let parameter = receiver.parameter;
        match argument.borrow {
            Borrow::Shared => &Lends::SHARED,
            Borrow::Mutable => &Lends::MUTABLE,
            Borrow::Reborrow => <dyn Passing>::reborrowed(parameter),
            Borrow::Deref(_) => &Copies,
            Borrow::Collapse(_) => <dyn Passing>::collapsed(argument),
            Borrow::Passthrough => <dyn Passing>::through_reference(argument, parameter),
            _ => <dyn Passing>::unadjusted(argument, receiver.target, rules),
        }
    }

    pub fn kept(argument: &TypedArgument, rules: &LoanRules<'_>) -> &'static dyn Passing {
        match rules.type_moves().moving(&argument.value.ty) {
            None => &Stays,
            Some(_) if argument.value.ty.is_reference() => &Touches::KEPT_REFERENCE,
            Some(_) => &Touches::KEPT_VALUE,
        }
    }

    fn unadjusted(
        argument: &TypedArgument,
        target: ValueTarget<'_>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        if argument.borrow != Borrow::None {
            return &Holds;
        }
        let Some(moving) = rules.type_moves().moving(&argument.value.ty) else {
            return &Holds;
        };
        match (Self::operand_use(argument, target, rules), moving) {
            (OperandUse::Untouched, _) => &Stays,
            (OperandUse::Borrowed, _) => &Touches::READ,
            (OperandUse::PossiblyTaken, _) => &Moves::POSSIBLY,
            (OperandUse::Taken, Moving::Always) => &Moves::SURELY,
            (OperandUse::Taken, Moving::WithItsClosures) => &Holds,
        }
    }

    fn operand_use(
        argument: &TypedArgument,
        target: ValueTarget<'_>,
        rules: &LoanRules<'_>,
    ) -> OperandUse {
        match LoanPlace::of(&argument.value) {
            Some(_) => rules.value_uses().by(target),
            None => OperandUse::Taken,
        }
    }

    fn collapsed(argument: &TypedArgument) -> &'static dyn Passing {
        if argument
            .layers_collapsed_onto_a_shared_reference()
            .is_some()
        {
            &Collapses
        } else {
            &Holds
        }
    }

    fn reborrowed(parameter: Option<&Type>) -> &'static dyn Passing {
        match ChangedRoot::reborrow_kind(parameter) {
            ReferenceKind::Shared => &Lends::SHARED,
            ReferenceKind::Mutable => &Lends::MUTABLE,
        }
    }

    fn through_reference(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> &'static dyn Passing {
        match parameter {
            _ if !argument.value.ty.is_reference() => &Holds,
            Some(Type::Mut(..)) => &Lends::MUTABLE,
            Some(Type::Ref(..)) => &Lends::SHARED,
            _ if Self::coerces_to_shared(argument) => &Lends::SHARED,
            _ => &Holds,
        }
    }

    fn coerces_to_shared(argument: &TypedArgument) -> bool {
        matches!(argument.value.ty, Type::Mut(..))
    }
}

impl<'a> PassedArgument<'a> {
    pub fn new(
        argument: &'a TypedArgument,
        held: Holdings,
        stored: &'a StoredReferences<'a>,
    ) -> Self {
        Self {
            argument,
            held,
            stored,
        }
    }

    fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(&self.argument.value)
    }

    fn span(&self) -> Span {
        self.argument.value.span
    }

    fn borrowed(self) -> PassedHoldings {
        PassedHoldings::kept(
            self.stored
                .held_by_a_borrow_of(&self.argument.value, self.held),
        )
    }

    fn copied(self) -> Holdings {
        self.stored.copied_from(&self.argument.value, self.held)
    }

    fn collapsed(self) -> Holdings {
        let layers = self
            .argument
            .layers_collapsed_onto_a_shared_reference()
            .unwrap_or_default();
        CrossedLayers::from(layers).dropped_from(self.held)
    }
}

impl Passing for Lends {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        let lent = argument
            .place()
            .map(|place| lender.lend(Lending::new(place, self.kind, argument.span())))
            .unwrap_or_default();
        argument.borrowed().lending(lent)
    }
}

impl Passing for Moves {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        if let Some(place) = argument.place() {
            lender.move_out(MovedPart {
                place,
                access: self.access,
                moving: Moving::Always,
                span: argument.span(),
            });
        }
        PassedHoldings::kept(argument.copied())
    }
}

impl Passing for Touches {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        if let Some(place) = argument.place() {
            lender.access(PlaceAccess::new(place, self.access, argument.span()));
        }
        PassedHoldings::kept(argument.copied())
    }
}

impl Passing for Stays {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(argument.copied())
    }
}

impl Passing for Copies {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, _argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(Holdings::default())
    }
}

impl Passing for Collapses {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(argument.collapsed())
    }
}

impl Passing for Holds {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(argument.held)
    }
}

#[cfg(test)]
mod tests {
    use super::{PassedArgument, Passing, Receiver};
    use crate::core::BindingId;
    use crate::ownership::every_borrow_kept::EveryBorrowKept;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::scoped_regions::ScopedRegions;
    use crate::ownership::loans::value_target::ValueTarget;
    use crate::ownership::result_ties::ResultTies;
    use crate::source::SourceMap;
    use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct PassingFixture {
        source: LambdaSource,
        sources: SourceMap,
    }

    struct Outcome {
        takes_the_place: bool,
        accesses: Vec<String>,
        passes_a_loan: bool,
        passes_its_own_holdings: bool,
    }

    impl PassingFixture {
        fn binding_of(argument: &TypedArgument) -> BindingId {
            match argument.value.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(binding)) => binding,
                _ => unreachable!("the fixture passes locals"),
            }
        }

        const SOURCE: &str = "(defn main ()\n  (local v (vec 1))\n  (local n 1)\n  (local r (ref v))\n  (println n (len v) (len r)))";

        fn new() -> Self {
            let mut sources = SourceMap::default();
            sources.add("fixture.knv", Self::SOURCE);
            Self {
                source: LambdaSource::new(Self::SOURCE),
                sources,
            }
        }

        fn receiver(parameter: Option<&Type>) -> Receiver<'_> {
            Receiver {
                parameter,
                target: ValueTarget::Value,
            }
        }

        fn argument(&self, local: &str, borrow: Borrow) -> TypedArgument {
            let binder = self.source.binder(local);
            TypedArgument {
                value: TypedExpr {
                    kind: TypedExprKind::Leaf(TypedLeaf::Local(binder.binding)),
                    ty: binder.ty.clone(),
                    span: binder.span,
                },
                borrow,
            }
        }

        fn passes_the_holdings_of_a_value_that_is_no_place(&self, borrow: Borrow) -> bool {
            let argument = TypedArgument {
                value: self.source.bound("n").clone(),
                borrow,
            };
            let rules = LoanRules::new(
                self.source.program(),
                ResultTies::new(self.source.program()),
                EveryBorrowKept,
            );
            let passing = <dyn Passing>::of(&argument, &Self::receiver(None), &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let regions = ScopedRegions::default();
            let mut lender = Lender::new(&mut graph, &mut loans, &regions);
            let held = Holdings::from(HeldValue::of(self.source.binder("v").binding));
            let passed = passing.pass(
                PassedArgument::new(&argument, held, &rules.stored_references()),
                &mut lender,
            );
            passed.all().values().next().is_some()
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            let argument = self.argument(local, borrow);
            let rules = LoanRules::new(
                self.source.program(),
                ResultTies::new(self.source.program()),
                EveryBorrowKept,
            );
            let passing = <dyn Passing>::of(&argument, &Self::receiver(parameter), &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let regions = ScopedRegions::default();
            let passed = {
                let mut lender = Lender::new(&mut graph, &mut loans, &regions);
                let held = Holdings::from(HeldValue::of(Self::binding_of(&argument)));
                passing.pass(
                    PassedArgument::new(&argument, held, &rules.stored_references()),
                    &mut lender,
                )
            };
            let names = LoanNames::new(&self.source.program().bindings, &self.sources);
            let accesses = graph
                .finished()
                .points()
                .flat_map(|(_, facts)| {
                    facts
                        .accesses()
                        .iter()
                        .map(|access| names.access(access))
                        .collect::<Vec<_>>()
                })
                .map(|written| {
                    written
                        .split_once(' ')
                        .map(|(_, verb)| verb.to_string())
                        .unwrap_or(written)
                })
                .collect();
            Outcome {
                takes_the_place: passing.takes_the_place(),
                accesses,
                passes_a_loan: passed.all().loans().next().is_some(),
                passes_its_own_holdings: passed.all().values().next().is_some(),
            }
        }
    }

    #[test]
    fn a_borrow_adjustment_lends_its_place_and_passes_the_loan() {
        let fixture = PassingFixture::new();
        let shared = fixture.outcome("v", Borrow::Shared, None);
        let changed = fixture.outcome("v", Borrow::Reborrow, None);
        let reading = Type::shared(Type::unit());
        let read = fixture.outcome("v", Borrow::Reborrow, Some(&reading));
        assert_eq!(read.accesses, ["borrow `v`"]);
        assert!(shared.takes_the_place && shared.passes_a_loan);
        assert_eq!(shared.accesses, ["borrow `v`"]);
        assert_eq!(changed.accesses, ["change `v`"]);
    }

    #[test]
    fn a_lent_value_that_is_no_place_still_passes_what_it_holds() {
        let fixture = PassingFixture::new();
        assert!(fixture.passes_the_holdings_of_a_value_that_is_no_place(Borrow::Shared));
    }

    #[test]
    fn a_dereference_copies_and_passes_nothing() {
        let copied = PassingFixture::new().outcome("r", Borrow::Deref(1), None);
        assert!(!copied.takes_the_place && !copied.passes_a_loan);
        assert!(copied.accesses.is_empty());
    }

    #[test]
    fn a_reference_passed_through_lends_as_its_parameter_takes_it() {
        let fixture = PassingFixture::new();
        let changing = Type::mutable(Type::unit());
        let reading = Type::shared(Type::unit());
        let lent = fixture.outcome("r", Borrow::Passthrough, Some(&changing));
        assert!(lent.passes_its_own_holdings);
        assert_eq!(
            fixture
                .outcome("r", Borrow::Passthrough, Some(&changing))
                .accesses,
            ["change `r`"]
        );
        assert_eq!(
            fixture
                .outcome("r", Borrow::Passthrough, Some(&reading))
                .accesses,
            ["borrow `r`"]
        );
        assert!(
            fixture
                .outcome("r", Borrow::Passthrough, None)
                .accesses
                .is_empty()
        );
    }

    #[test]
    fn an_unadjusted_value_moves_unless_it_is_copy() {
        let fixture = PassingFixture::new();
        let moved = fixture.outcome("v", Borrow::None, None);
        assert!(moved.takes_the_place && moved.passes_its_own_holdings);
        assert_eq!(moved.accesses, ["move `v`"]);
        assert!(fixture.outcome("n", Borrow::None, None).accesses.is_empty());
    }
}
