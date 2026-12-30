use super::holdings::Holdings;
use super::lender::Lender;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::passing::PassedArgument;
use super::place_walk::PlaceWalk;
use crate::core::ReferenceKind;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument, TypedExpr};

pub trait Passing {
    fn evaluated_value<'e>(&self, argument: &'e TypedArgument) -> &'e TypedExpr {
        &argument.value
    }

    fn takes_the_place(&self) -> bool;

    fn waits_for_the_call(&self) -> bool;

    fn lends_its_results_as_mut(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings;
}

pub struct Lends {
    kind: &'static dyn LoanKind,
}

pub struct Reborrows {
    lends: Lends,
}

pub struct LendsAsWritten;

pub struct Moves;

pub struct Holds;

pub struct Copies;

pub struct CopiesHeldBorrows;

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
            Borrow::Shared => <dyn Passing>::shared(&argument.value.ty, parameter, rules),
            Borrow::Mutable => &Lends::MUTABLE,
            Borrow::Reborrow => <dyn Passing>::reborrowed(parameter),
            Borrow::Deref(references) => {
                <dyn Passing>::dereferenced(&argument.value.ty, references, rules)
            }
            Borrow::Passthrough => <dyn Passing>::through_reference(argument, parameter),
            _ => <dyn Passing>::unadjusted(argument, rules),
        }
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
        let may_move_a_place =
            argument.borrow == Borrow::None && PlaceWalk::follows(&argument.value);
        if may_move_a_place && rules.moves(&argument.value.ty) {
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
            &CopiesHeldBorrows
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
    ) -> &'static dyn Passing {
        match parameter {
            _ if !argument.value.ty.is_reference() => &Holds,
            Some(Type::Mut(..)) => &Reborrows::MUTABLE,
            Some(Type::Ref(..)) => &Reborrows::SHARED,
            _ if Self::coerces_to_shared(argument) => &Reborrows::SHARED,
            _ => &Holds,
        }
    }

    fn coerces_to_shared(argument: &TypedArgument) -> bool {
        matches!(argument.value.ty, Type::Mut(..))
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
        let (held, lent) = argument.lent(self.kind, lender);
        PassedHoldings::new(held.borrowed(), lent)
    }
}

impl Passing for Reborrows {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn waits_for_the_call(&self) -> bool {
        self.lends.waits_for_the_call()
    }

    fn lends_its_results_as_mut(&self) -> bool {
        self.lends.kind.is_exclusive()
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        let (held, lent) = argument.lent(self.lends.kind, lender);
        PassedHoldings::new(held.reference(), lent)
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
        let place = self.evaluated_value(argument.argument());
        let held = argument.lent_as_written(place, lender).held().read();
        PassedHoldings::new(held, Holdings::default())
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
        argument.move_out(lender);
        PassedHoldings::new(argument.held().read(), Holdings::default())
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
        argument.copy(lender);
        PassedHoldings::new(Holdings::default(), Holdings::default())
    }
}

impl Passing for CopiesHeldBorrows {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn waits_for_the_call(&self) -> bool {
        false
    }

    fn pass(&self, argument: PassedArgument<'_>, lender: &mut Lender<'_>) -> PassedHoldings {
        argument.copy(lender);
        PassedHoldings::new(argument.held().read(), Holdings::default())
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
        PassedHoldings::new(argument.held().read(), Holdings::default())
    }
}

#[cfg(test)]
mod tests {
    use super::Passing;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::awaiting::AwaitedLoans;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::passing::PassedArgument;
    use crate::ownership::loans::point_id::PointId;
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

        const SOURCE: &str = "(defn main ()\n  (local v (vec 1))\n  (local n 1)\n  (local r (ref v))\n  (local m (mut n))\n  (local o (first v))\n  (local p (ref o))\n  (println (len v) (len r) (deref m) (unwrap (deref p))))";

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
            let mut awaited = AwaitedLoans::default();
            let lent = (&mut loans, &mut awaited);
            let mut lender = Lender::new(&mut graph, lent, PointId::ENTRY);
            let held = Holdings::from(HeldValue::of(self.source.binder("v").binding));
            let passed = passing.pass(PassedArgument::new(&argument, 0, held.into()), &mut lender);
            passed.received().known().values().next().is_some()
        }

        fn waits_for_the_call(&self, local: &str, borrow: Borrow) -> bool {
            self.outcome(local, borrow, None).waits_for_the_call
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            self.outcome_of(&self.argument(local, borrow), parameter)
        }

        fn outcome_of(&self, argument: &TypedArgument, parameter: Option<&Type>) -> Outcome {
            let rules = self.rules();
            let passing = <dyn Passing>::of(argument, parameter, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let passed = {
                let mut awaited = AwaitedLoans::default();
                let lent = (&mut loans, &mut awaited);
                let mut lender = Lender::new(&mut graph, lent, PointId::ENTRY);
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
                waits_for_the_call: passing.waits_for_the_call(),
                accesses,
                passes_a_loan: passed.received().known().loans().next().is_some(),
                passes_its_own_holdings: passed.received().known().values().next().is_some(),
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
    fn a_dereference_of_a_value_that_holds_a_borrow_copies_it_and_passes_the_borrow() {
        let copied = PassingFixture::new().outcome("p", Borrow::Deref(1), None);
        assert!(!copied.takes_the_place && !copied.waits_for_the_call);
        assert!(copied.passes_its_own_holdings);
        assert_eq!(copied.accesses, ["copy `p`"]);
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
