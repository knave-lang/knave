use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::lent_extent::LentExtent;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::stored_references::StoredReferences;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument};

pub trait Passing {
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
    extent: LentExtent,
}

pub struct Moves;

pub struct Copies;

pub struct Holds;

pub struct Collapses;

impl Lends {
    const SHARED: Self = Self {
        kind: &SharedLoan,
        extent: LentExtent::Place,
    };
    const MUTABLE: Self = Self {
        kind: &MutableLoan,
        extent: LentExtent::Place,
    };
    const SHARED_REFERENT: Self = Self {
        kind: &SharedLoan,
        extent: LentExtent::Referent,
    };
    const MUTABLE_REFERENT: Self = Self {
        kind: &MutableLoan,
        extent: LentExtent::Referent,
    };

    fn lending(&self, place: LoanPlace, span: Span) -> Lending {
        Lending::new(place, self.kind, span).reaching(self.extent)
    }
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
        if rules.caution().lends_by_default() {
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
        match argument.borrow {
            Borrow::None => Some(<dyn Passing>::unadjusted(argument, rules)),
            Borrow::Deref(_) => Some(&Copies),
            Borrow::Collapse(_) => <dyn Passing>::collapsed(argument),
            Borrow::Passthrough => <dyn Passing>::through_reference(argument, parameter),
            _ => <dyn Passing>::lent(argument.borrow, parameter),
        }
    }

    fn lent(borrow: Borrow, parameter: Option<&Type>) -> Option<&'static dyn Passing> {
        match borrow {
            Borrow::Shared => Some(&Lends::SHARED),
            Borrow::Mutable => Some(&Lends::MUTABLE),
            Borrow::Reborrow => Some(<dyn Passing>::reborrowed(parameter)),
            _ => None,
        }
    }

    fn unadjusted(argument: &TypedArgument, rules: &LoanRules<'_>) -> &'static dyn Passing {
        if rules.moves(&argument.value.ty) {
            &Moves
        } else {
            &Holds
        }
    }

    fn collapsed(argument: &TypedArgument) -> Option<&'static dyn Passing> {
        argument
            .layers_collapsed_onto_a_shared_reference()
            .map(|_| &Collapses as &'static dyn Passing)
    }

    fn reborrowed(parameter: Option<&Type>) -> &'static dyn Passing {
        match ChangedRoot::reborrow_kind(parameter) {
            ReferenceKind::Shared => &Lends::SHARED_REFERENT,
            ReferenceKind::Mutable => &Lends::MUTABLE_REFERENT,
        }
    }

    fn through_reference(
        argument: &TypedArgument,
        parameter: Option<&Type>,
    ) -> Option<&'static dyn Passing> {
        match parameter {
            _ if !argument.value.ty.is_reference() => None,
            Some(Type::Mut(..)) => Some(&Lends::MUTABLE_REFERENT),
            Some(Type::Ref(..)) => Some(&Lends::SHARED_REFERENT),
            _ if Self::coerces_to_shared(argument) => Some(&Lends::SHARED_REFERENT),
            _ => Some(&Holds),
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

    fn lend_as_a_temporary(&self, lender: &mut Lender<'_>) {
        lender.lend_temporary(&self.argument.value, &self.held);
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
        match argument.place() {
            Some(place) => {
                let lent = lender.lend(self.lending(place, argument.span()));
                argument.borrowed().lending(lent)
            }
            None => {
                argument.lend_as_a_temporary(lender);
                argument.borrowed()
            }
        }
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
    use super::{PassedArgument, Passing};
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_records::BodyRecords;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::ownership::loans::loan_premises::LoanPremises;
    use crate::ownership::loans::loan_rules::LoanRules;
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
            let rules = LoanRules::from(LoanPremises::from(self.source.program()));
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
            let passed = passing.pass(
                PassedArgument::new(&argument, held, &rules.stored_references()),
                &mut lender,
            );
            passed.all().values().next().is_some()
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            let argument = self.argument(local, borrow);
            let rules = LoanRules::from(LoanPremises::from(self.source.program()));
            self.outcome_of(<dyn Passing>::of(&argument, parameter, &rules), &argument)
        }

        fn outcome_of(&self, passing: &dyn Passing, argument: &TypedArgument) -> Outcome {
            let rules = LoanRules::from(LoanPremises::from(self.source.program()));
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
        let rules = LoanRules::from(LoanPremises::from(fixture.source.program()));
        let argument = fixture.argument("v", Borrow::Passthrough);
        assert!(<dyn Passing>::known(&argument, None, &rules).is_none());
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
