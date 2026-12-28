use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::stored_references::StoredReferences;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument, TypedExpr};

pub trait Passing {
    fn evaluated_value<'e>(&self, argument: &'e TypedArgument) -> &'e TypedExpr {
        &argument.value
    }

    fn takes_the_place(&self) -> bool;

    fn waits_for_the_call(&self) -> bool;

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings;
}

pub struct PassedArgument<'a> {
    argument: &'a TypedArgument,
    value: &'a TypedExpr,
    held: Holdings,
    stored: &'a StoredReferences<'a>,
}

pub struct Lends {
    kind: &'static dyn LoanKind,
}

pub struct LendsAsWritten;

pub struct Moves;

pub struct Copies;

pub struct Holds;

pub struct Collapses;

impl Lends {
    const SHARED: Self = Self { kind: &SharedLoan };
    const MUTABLE: Self = Self { kind: &MutableLoan };
}

impl dyn Passing {
    pub fn of(
        argument: &TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        if Self::lends_as_written(argument) {
            &LendsAsWritten
        } else {
            <dyn Passing>::adjusted(argument, parameter, rules)
        }
    }

    fn lends_as_written(argument: &TypedArgument) -> bool {
        matches!(
            argument.borrow,
            Borrow::None | Borrow::Passthrough | Borrow::Reborrow
        ) && ChangedRoot::written_loan(&argument.value).is_some()
    }

    fn adjusted(
        argument: &TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        match argument.borrow {
            Borrow::Shared => &Lends::SHARED,
            Borrow::Mutable => &Lends::MUTABLE,
            Borrow::Reborrow => <dyn Passing>::reborrowed(parameter),
            Borrow::Deref(_) => &Copies,
            Borrow::Collapse(_) => <dyn Passing>::collapsed(argument),
            Borrow::Passthrough => <dyn Passing>::through_reference(argument, parameter),
            _ => <dyn Passing>::unadjusted(argument, rules),
        }
    }

    fn unadjusted(argument: &TypedArgument, rules: &LoanRules<'_>) -> &'static dyn Passing {
        if argument.borrow == Borrow::None && rules.moves(&argument.value.ty) {
            &Moves
        } else {
            &Holds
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
            value: &argument.value,
            held,
            stored,
        }
    }

    fn beneath_its_written_loan(self) -> Self {
        Self {
            value: ChangedRoot::written_loan(self.value).unwrap_or(self.value),
            ..self
        }
    }

    fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(self.value)
    }

    fn span(&self) -> Span {
        self.value.span
    }

    fn lending(&self, place: LoanPlace, kind: &'static dyn LoanKind) -> Lending {
        let lending = Lending::new(place, kind, self.span());
        match self.argument.borrow {
            Borrow::Passthrough | Borrow::Reborrow => lending.of_referent(),
            _ => lending,
        }
    }

    fn borrowed(self) -> PassedHoldings {
        PassedHoldings::kept(self.stored.held_by_a_borrow_of(self.value, self.held))
    }

    fn copied(self) -> Holdings {
        self.stored.copied_from(self.value, self.held)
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

    fn waits_for_the_call(&self) -> bool {
        self.kind.is_exclusive()
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        let lent = argument
            .place()
            .map(|place| lender.lend(argument.lending(place, self.kind)))
            .unwrap_or_default();
        argument.borrowed().lending(lent)
    }
}

impl Passing for LendsAsWritten {
    fn evaluated_value<'e>(&self, argument: &'e TypedArgument) -> &'e TypedExpr {
        ChangedRoot::written_loan(&argument.value).unwrap_or(&argument.value)
    }

    fn takes_the_place(&self) -> bool {
        true
    }

    fn waits_for_the_call(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        Lends::MUTABLE.pass(argument.beneath_its_written_loan(), lender)
    }
}

impl Passing for Moves {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn waits_for_the_call(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        if let Some(place) = argument.place() {
            lender.move_out(place, argument.span());
        }
        PassedHoldings::kept(argument.copied())
    }
}

impl Passing for Copies {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn waits_for_the_call(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        if let Some(place) = argument.place() {
            lender.copy(place, argument.span());
        }
        PassedHoldings::kept(Holdings::default())
    }
}

impl Passing for Collapses {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn waits_for_the_call(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(argument.collapsed())
    }
}

impl Passing for Holds {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn waits_for_the_call(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::kept(argument.held)
    }
}

#[cfg(test)]
mod tests {
    use super::{PassedArgument, Passing};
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
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::result_ties::ResultTies;
    use crate::source::SourceMap;
    use crate::types::{
        Borrow, ChangedRoot, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    };

    struct PassingFixture {
        source: LambdaSource,
        sources: SourceMap,
    }

    struct Outcome {
        takes_the_place: bool,
        waits_for_the_call: bool,
        accesses: Vec<String>,
        passes_a_loan: bool,
        passes_its_own_holdings: bool,
    }

    impl PassingFixture {
        fn binding_of(argument: &TypedArgument) -> BindingId {
            (argument.value.place_root())
                .or_else(|| ChangedRoot::written_loan(&argument.value)?.place_root())
                .expect("the fixture passes locals and their written loans")
        }

        const SOURCE: &str = "(defn main ()\n  (local v (vec 1))\n  (local n 1)\n  (local r (ref v))\n  (local m (mut n))\n  (println (len v) (len r) (deref m)))";

        fn new() -> Self {
            let mut sources = SourceMap::default();
            sources.add("fixture.knv", Self::SOURCE);
            Self {
                source: LambdaSource::new(Self::SOURCE),
                sources,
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
            let passing = <dyn Passing>::of(&argument, None, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
            let held = Holdings::from(HeldValue::of(self.source.binder("v").binding));
            let passed = passing.pass(
                PassedArgument::new(&argument, held, &rules.stored_references()),
                &mut lender,
            );
            passed.all().values().next().is_some()
        }

        fn waits_for_the_call(&self, local: &str, borrow: Borrow) -> bool {
            self.outcome(local, borrow, None).waits_for_the_call
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            self.outcome_of(&self.argument(local, borrow), parameter)
        }

        fn outcome_of(&self, argument: &TypedArgument, parameter: Option<&Type>) -> Outcome {
            let rules = LoanRules::new(
                self.source.program(),
                ResultTies::new(self.source.program()),
                EveryBorrowKept,
            );
            let passing = <dyn Passing>::of(argument, parameter, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let passed = {
                let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
                let held = Holdings::from(HeldValue::of(Self::binding_of(argument)));
                passing.pass(
                    PassedArgument::new(argument, held, &rules.stored_references()),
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
                        .map(|access| access.written(&names))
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
                waits_for_the_call: passing.waits_for_the_call(),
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
    fn a_shared_loan_and_a_copy_happen_where_the_argument_stands() {
        let fixture = PassingFixture::new();
        assert!(!fixture.waits_for_the_call("v", Borrow::Shared));
        assert!(!fixture.waits_for_the_call("r", Borrow::Deref(1)));
    }

    #[test]
    fn every_other_argument_passes_at_the_call() {
        let fixture = PassingFixture::new();
        assert!(fixture.waits_for_the_call("v", Borrow::Mutable));
        assert!(fixture.waits_for_the_call("v", Borrow::None));
        assert!(fixture.waits_for_the_call("n", Borrow::None));
    }

    #[test]
    fn a_written_mut_lends_the_place_beneath_it_at_the_call() {
        let fixture = PassingFixture::new();
        for borrow in [Borrow::None, Borrow::Passthrough, Borrow::Reborrow] {
            let argument = TypedArgument {
                value: fixture.source.bound("m").clone(),
                borrow,
            };
            let lent = fixture.outcome_of(&argument, None);
            assert_eq!(lent.accesses, ["change `n`"], "{borrow:?}");
            assert!(lent.waits_for_the_call && lent.passes_a_loan, "{borrow:?}");
        }
    }

    #[test]
    fn a_lent_value_that_is_no_place_still_passes_what_it_holds() {
        let fixture = PassingFixture::new();
        assert!(fixture.passes_the_holdings_of_a_value_that_is_no_place(Borrow::Shared));
    }

    #[test]
    fn a_dereference_copies_from_its_place_and_passes_nothing() {
        let copied = PassingFixture::new().outcome("r", Borrow::Deref(1), None);
        assert!(!copied.takes_the_place && !copied.passes_a_loan);
        assert_eq!(copied.accesses, ["copy `r`"]);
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
