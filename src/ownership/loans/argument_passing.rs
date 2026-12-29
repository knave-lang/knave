use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::place_holdings::PlaceHoldings;
use super::place_walk::PlaceWalk;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument};

pub trait Passing {
    fn takes_the_place(&self) -> bool;

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings;
}

pub struct PassedArgument<'a> {
    argument: &'a TypedArgument,
    held: PlaceHoldings,
}

pub struct Lends {
    kind: &'static dyn LoanKind,
}

pub struct Reborrows {
    lends: Lends,
}

pub struct Moves;

pub struct Holds;

pub struct Copies;

impl Lends {
    const SHARED: Self = Self { kind: &SharedLoan };
    const MUTABLE: Self = Self { kind: &MutableLoan };
}

impl Reborrows {
    const SHARED: Self = Self {
        lends: Lends::SHARED,
    };
    const MUTABLE: Self = Self {
        lends: Lends::MUTABLE,
    };
}

impl dyn Passing {
    pub fn of(
        argument: &TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        <dyn Passing>::known(argument, parameter, rules)
            .unwrap_or_else(|| <dyn Passing>::unknown(parameter, rules))
    }

    fn unknown(parameter: Option<&Type>, rules: &LoanRules<'_>) -> &'static dyn Passing {
        if rules.borrow_holding_types().caution().lends_by_default() {
            <dyn Passing>::lending_the_place(parameter)
        } else {
            &Holds
        }
    }

    fn lending_the_place(parameter: Option<&Type>) -> &'static dyn Passing {
        match parameter {
            Some(Type::Mut(..)) => &Lends::MUTABLE,
            _ => &Lends::SHARED,
        }
    }

    fn known(
        argument: &TypedArgument,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> Option<&'static dyn Passing> {
        let passed = &argument.value.ty;
        match argument.borrow {
            Borrow::None => Some(<dyn Passing>::unadjusted(argument, rules)),
            Borrow::Deref(references) => {
                Some(<dyn Passing>::dereferenced(passed, references, rules))
            }
            Borrow::Collapse(_) => <dyn Passing>::collapsed(argument),
            Borrow::Passthrough => <dyn Passing>::through_reference(argument, parameter),
            Borrow::Shared => Some(<dyn Passing>::shared(passed, parameter, rules)),
            _ => <dyn Passing>::lent_mutably(argument.borrow, parameter),
        }
    }

    fn lent_mutably(borrow: Borrow, parameter: Option<&Type>) -> Option<&'static dyn Passing> {
        match borrow {
            Borrow::Mutable => Some(&Lends::MUTABLE),
            Borrow::Reborrow => Some(<dyn Passing>::reborrowed(parameter)),
            _ => None,
        }
    }

    fn collapsed(argument: &TypedArgument) -> Option<&'static dyn Passing> {
        argument
            .layers_collapsed_onto_a_shared_reference()
            .map(|_| &Holds as &'static dyn Passing)
    }

    fn shared(
        passed: &Type,
        parameter: Option<&Type>,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        let coerces_back = parameter.is_some_and(|parameter| {
            matches!(parameter, Type::Ref(..)) && Self::takes_no_further_layer(passed, parameter)
        });
        if coerces_back || rules.borrow_holding_types().is_a_view(passed) {
            &Reborrows::SHARED
        } else {
            &Lends::SHARED
        }
    }

    fn takes_no_further_layer(passed: &Type, parameter: &Type) -> bool {
        parameter.depth_of_references_and_muts() <= passed.depth_of_references_and_muts()
    }

    fn unadjusted(argument: &TypedArgument, rules: &LoanRules<'_>) -> &'static dyn Passing {
        if PlaceWalk::follows(&argument.value) && rules.moves(&argument.value.ty) {
            &Moves
        } else {
            &Holds
        }
    }

    fn dereferenced(
        reference: &Type,
        references: usize,
        rules: &LoanRules<'_>,
    ) -> &'static dyn Passing {
        let copied = (0..references).fold(reference, |ty, _| match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => referent,
            _ => ty,
        });
        if (rules.values()).follows_a_copy(copied, rules.borrow_holding_types()) {
            &Holds
        } else {
            &Copies
        }
    }

    fn reborrowed(parameter: Option<&Type>) -> &'static dyn Passing {
        match ChangedRoot::reborrow_kind(parameter) {
            ReferenceKind::Shared => &Reborrows::SHARED,
            ReferenceKind::Mutable => &Reborrows::MUTABLE,
        }
    }

    fn through_reference(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<&'static dyn Passing> {
        match parameter {
            _ if !argument.value.ty.is_reference() => None,
            Some(Type::Mut(..)) => Some(&Reborrows::MUTABLE),
            Some(Type::Ref(..)) => Some(&Reborrows::SHARED),
            _ if Self::coerces_to_shared(argument) => Some(&Reborrows::SHARED),
            _ => Some(&Holds),
        }
    }

    fn coerces_to_shared(argument: &TypedArgument) -> bool {
        matches!(argument.value.ty, Type::Mut(..))
    }
}

impl<'a> PassedArgument<'a> {
    pub fn new(argument: &'a TypedArgument, layers_taken_off: usize, held: PlaceHoldings) -> Self {
        Self {
            argument,
            held: Self::behind(&argument.value.ty, layers_taken_off, held),
        }
    }

    fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(&self.argument.value)
    }

    fn span(&self) -> Span {
        self.argument.value.span
    }

    fn lent(
        self,
        kind: &'static dyn LoanKind,
        lender: &mut Lender<'_>,
    ) -> (PlaceHoldings, Holdings) {
        let lent = match self.place() {
            Some(place) => {
                let lending = Lending::new(place, kind, self.span());
                lender.lend(lending.over(self.argument.borrow.into()))
            }
            None => {
                (lender.receipts()).add_temporary(&self.argument.value, self.held.as_ref());
                Holdings::default()
            }
        };
        (self.held, lent)
    }

    fn behind(passed: &Type, layers: usize, held: PlaceHoldings) -> PlaceHoldings {
        if layers == 0 {
            return held;
        }
        let reference = PlaceHoldings::from(held.reference());
        let (landed, reached) = (0..layers).fold((passed, reference), |(ty, held), _| match ty {
            Type::Ref(_, referent) => (&**referent, held.referent(ReferenceKind::Shared)),
            Type::Mut(_, referent) => (&**referent, held.referent(ReferenceKind::Mutable)),
            _ => (ty, held),
        });
        match landed {
            Type::Mut(..) => reached.reference().into(),
            _ => reached.read().into(),
        }
    }
}

impl Passing for Lends {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        let (held, lent) = argument.lent(self.kind, lender);
        PassedHoldings::new(held.borrowed(), lent)
    }
}

impl Passing for Reborrows {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        let (held, lent) = argument.lent(self.lends.kind, lender);
        PassedHoldings::new(held.reference(), lent)
    }
}

impl Passing for Moves {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        if let Some(place) = argument.place() {
            lender.move_out(place, argument.span());
        }
        PassedHoldings::new(argument.held.read(), Holdings::default())
    }
}

impl Passing for Copies {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, _argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::new(Holdings::default(), Holdings::default())
    }
}

impl Passing for Holds {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, _lender: &mut Lender<'_>) -> PassedHoldings {
        PassedHoldings::new(argument.held.read(), Holdings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::{PassedArgument, Passing};
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::SlotMove;
    use crate::ownership::loans::body_records::BodyRecords;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::receipts::Receipts;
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
        const OUTER: LoanId = LoanId::Lent(0);
        const INNER: LoanId = LoanId::Lent(1);
        const INNERMOST: LoanId = LoanId::Lent(2);

        fn loans_behind(layers: usize, passed: &Type) -> Vec<LoanId> {
            let held = [Self::INNER, Self::OUTER].into_iter().fold(
                Holdings::from(Self::INNERMOST),
                |referent, reference| {
                    (referent.moved(&SlotMove::INTO_A_REFERENCE.into()))
                        .merged(Holdings::from(reference))
                },
            );
            let behind = PassedArgument::behind(passed, layers, held.into()).read();
            behind.loans().map(|(_, loan)| loan).collect()
        }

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

        fn rules(&self) -> LoanRules<'_> {
            LoanSource::rules(self.source.program())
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
            let rules = self.rules();
            let passing = <dyn Passing>::of(&argument, None, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let mut receipts = Receipts::default();
            let records = BodyRecords {
                graph: &mut graph,
                loans: &mut loans,
                receipts: &mut receipts,
            };
            let mut lender = Lender::new(records, PointId::ENTRY);
            let held = Holdings::from(HeldValue::of(self.source.binder("v").binding));
            let passed = passing.pass(PassedArgument::new(&argument, 0, held.into()), &mut lender);
            passed.received().known().values().next().is_some()
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            let argument = self.argument(local, borrow);
            let rules = self.rules();
            self.outcome_of(<dyn Passing>::of(&argument, parameter, &rules), &argument)
        }

        fn outcome_of(&self, passing: &dyn Passing, argument: &TypedArgument) -> Outcome {
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let mut receipts = Receipts::default();
            let passed = {
                let records = BodyRecords {
                    graph: &mut graph,
                    loans: &mut loans,
                    receipts: &mut receipts,
                };
                let mut lender = Lender::new(records, PointId::ENTRY);
                let held = Holdings::from(HeldValue::of(Self::binding_of(argument)));
                passing.pass(PassedArgument::new(argument, 0, held.into()), &mut lender)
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
                accesses,
                passes_a_loan: passed.received().loans().next().is_some(),
                passes_its_own_holdings: passed.received().known().values().next().is_some(),
            }
        }
    }

    #[test]
    fn a_layer_taken_off_leaves_the_loans_of_the_outer_shared_reference() {
        let twice = Type::shared(Type::shared(Type::unit()));
        assert_eq!(
            PassingFixture::loans_behind(1, &twice),
            [PassingFixture::INNER, PassingFixture::INNERMOST]
        );
    }

    #[test]
    fn a_layer_taken_off_a_mut_borrow_keeps_the_loans_of_the_outer_reference() {
        let changing = Type::shared(Type::mutable(Type::unit()));
        assert_eq!(
            PassingFixture::loans_behind(1, &changing),
            [
                PassingFixture::OUTER,
                PassingFixture::INNER,
                PassingFixture::INNERMOST
            ]
        );
    }

    #[test]
    fn only_a_mut_borrow_on_the_way_keeps_its_loans_beside_the_reached_one() {
        let reached = Type::mutable(Type::unit());
        let behind_shared = Type::shared(Type::shared(reached.clone()));
        let behind_changing = Type::mutable(Type::mutable(reached));
        assert_eq!(
            PassingFixture::loans_behind(2, &behind_shared),
            [PassingFixture::INNER, PassingFixture::INNERMOST]
        );
        assert_eq!(
            PassingFixture::loans_behind(2, &behind_changing),
            [
                PassingFixture::OUTER,
                PassingFixture::INNER,
                PassingFixture::INNERMOST
            ]
        );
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
    fn a_place_lent_by_default_lends_as_its_parameter_takes_it() {
        let fixture = PassingFixture::new();
        let argument = fixture.argument("v", Borrow::Pending(0));
        let changing = Type::mutable(Type::unit());
        let changed = <dyn Passing>::lending_the_place(Some(&changing));
        let read = <dyn Passing>::lending_the_place(None);
        assert_eq!(
            fixture.outcome_of(changed, &argument).accesses,
            ["change `v`"]
        );
        assert_eq!(fixture.outcome_of(read, &argument).accesses, ["borrow `v`"]);
    }

    #[test]
    fn a_value_passed_through_that_is_no_reference_has_no_known_passing() {
        let fixture = PassingFixture::new();
        let argument = fixture.argument("v", Borrow::Passthrough);
        assert!(<dyn Passing>::known(&argument, None, &fixture.rules()).is_none());
    }

    #[test]
    fn a_value_collapsed_onto_a_shared_reference_has_a_known_passing() {
        let fixture = PassingFixture::new();
        let collapsed = fixture.argument("r", Borrow::Collapse(0));
        let owned = fixture.argument("v", Borrow::Collapse(0));
        let rules = fixture.rules();
        assert!(<dyn Passing>::known(&collapsed, None, &rules).is_some());
        assert!(<dyn Passing>::known(&owned, None, &rules).is_none());
    }

    #[test]
    fn the_loan_check_records_no_loan_for_an_unknown_passing() {
        let fixture = PassingFixture::new();
        let unknown = fixture.outcome("v", Borrow::Pending(0), None);
        assert!(unknown.accesses.is_empty() && unknown.passes_its_own_holdings);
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
