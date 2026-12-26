use super::argument_rules::ArgumentRules;
use super::holdings::{BehindACopiedReference, BorrowedFrom, Holdings};
use super::item_owner::ItemOwner;
use super::layer_changes::LayerChanges;
use super::lender::Lender;
use super::lending::Lending;
use super::loan_kind::{LoanKind, MutableLoan, SharedLoan};
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::passed_value::PassedValue;
use super::temporary_loan::TemporaryLoan;
use crate::core::ReferenceKind;
use crate::types::{Borrow, ChangedRoot, Type, TypedArgument};

pub trait Passing {
    fn takes_the_place(&self) -> bool;

    fn held(&self, argument: PassedArgument<'_>, changes: &mut LayerChanges<'_>) -> Holdings;

    fn pass<'w>(&self, argument: PassedArgument<'w>, lender: &mut Lender<'_, 'w>)
    -> PassedHoldings;
}

pub struct PassedArgument<'w> {
    passed: PassedValue<'w>,
    held: Holdings,
    rules: &'w dyn ArgumentRules,
}

pub struct Lends {
    kind: &'static dyn LoanKind,
}

pub struct Moves;

pub struct Copies;

pub struct Collapses;

pub struct Holds;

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
        match argument.borrow {
            Borrow::Shared => &Lends::SHARED,
            Borrow::Mutable => &Lends::MUTABLE,
            Borrow::Reborrow => <dyn Passing>::reborrowed(parameter),
            Borrow::Deref(_) => &Copies,
            Borrow::Collapse(_) => &Collapses,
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

impl<'w> PassedArgument<'w> {
    pub fn new(passed: PassedValue<'w>, held: Holdings, rules: &'w dyn ArgumentRules) -> Self {
        Self {
            passed,
            held,
            rules,
        }
    }

    fn lent(self, changes: &mut LayerChanges<'_>) -> Holdings {
        self.rules.lent(self.passed.value, self.held, changes)
    }

    fn moved(self, changes: &mut LayerChanges<'_>) -> Holdings {
        self.rules.moved(self.passed.value, self.held, changes)
    }

    fn collapsed(self, changes: &mut LayerChanges<'_>) -> Holdings {
        self.rules
            .collapsed(self.passed.collapsed_references, self.held, changes)
    }
}

impl Passing for Lends {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn held(&self, argument: PassedArgument<'_>, changes: &mut LayerChanges<'_>) -> Holdings {
        argument.lent(changes)
    }

    fn pass<'w>(
        &self,
        argument: PassedArgument<'w>,
        lender: &mut Lender<'_, 'w>,
    ) -> PassedHoldings {
        let lent = match LoanPlace::of(argument.passed.value) {
            Some(place) => lender.lend(Lending::new(place, self.kind, argument.passed.value.span)),
            None => TemporaryLoan::of(argument.passed.value).held_by(lender),
        };
        let lent = if argument.passed.may_copy_a_reference() {
            Holdings::from(BehindACopiedReference(lent))
        } else {
            lent
        };
        let owner = ItemOwner::of(argument.passed.value);
        let borrowed = |held| Holdings::from(BorrowedFrom { owner, held });
        PassedHoldings::lending(borrowed(argument.held), borrowed(lent))
            .read_through(owner.when_read())
    }
}

impl Passing for Moves {
    fn takes_the_place(&self) -> bool {
        true
    }

    fn held(&self, argument: PassedArgument<'_>, changes: &mut LayerChanges<'_>) -> Holdings {
        argument.moved(changes)
    }

    fn pass<'w>(
        &self,
        argument: PassedArgument<'w>,
        lender: &mut Lender<'_, 'w>,
    ) -> PassedHoldings {
        if let Some(place) = LoanPlace::of(argument.passed.value) {
            lender.move_out(place, argument.passed.value.span);
        }
        PassedHoldings::from(argument.held)
    }
}

impl Passing for Copies {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn held(&self, _argument: PassedArgument<'_>, _changes: &mut LayerChanges<'_>) -> Holdings {
        Holdings::default()
    }

    fn pass<'w>(
        &self,
        _argument: PassedArgument<'w>,
        _lender: &mut Lender<'_, 'w>,
    ) -> PassedHoldings {
        PassedHoldings::from(Holdings::default())
    }
}

impl Passing for Holds {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn held(&self, argument: PassedArgument<'_>, _changes: &mut LayerChanges<'_>) -> Holdings {
        argument.held
    }

    fn pass<'w>(
        &self,
        argument: PassedArgument<'w>,
        _lender: &mut Lender<'_, 'w>,
    ) -> PassedHoldings {
        let source = ItemOwner::of(argument.passed.value).when_read();
        PassedHoldings::from(argument.held).read_through(source)
    }
}

impl Passing for Collapses {
    fn takes_the_place(&self) -> bool {
        false
    }

    fn held(&self, argument: PassedArgument<'_>, changes: &mut LayerChanges<'_>) -> Holdings {
        argument.collapsed(changes)
    }

    fn pass<'w>(
        &self,
        argument: PassedArgument<'w>,
        _lender: &mut Lender<'_, 'w>,
    ) -> PassedHoldings {
        PassedHoldings::from(argument.held)
    }
}

#[cfg(test)]
mod tests {
    use super::PassedArgument;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::adjusted_argument::AdjustedArgument;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::layer_marks::LayerMarks;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::loan_names::LoanNames;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::possible_holdings::PossibleHoldings;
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
            let rules = LoanRules::of(self.source.program());
            let adjusted = AdjustedArgument::new(&argument, None, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
            let held = Holdings::from(HeldValue::of(self.source.binder("v").binding));
            let passed = adjusted.passing.pass(
                PassedArgument::new(adjusted.passed, held, &PossibleHoldings),
                &mut lender,
            );
            passed.values().next().is_some()
        }

        fn returns_a_lent_temporary(&self, passed: Type, parameter: Type) -> bool {
            let mut argument = TypedArgument {
                value: self.source.bound("n").clone(),
                borrow: Borrow::Passthrough,
            };
            argument.value.ty = passed;
            let rules = LoanRules::of(self.source.program());
            let adjusted = AdjustedArgument::new(&argument, Some(&parameter), &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
            let held = Holdings::default();
            let lent = adjusted.passing.pass(
                PassedArgument::new(adjusted.passed, held, &PossibleHoldings),
                &mut lender,
            );
            (lent.into_parts().lent.loans())
                .any(|(layer, _)| LayerMarks::from(layer).return_a_temporary())
        }

        fn outcome(&self, local: &str, borrow: Borrow, parameter: Option<&Type>) -> Outcome {
            let argument = self.argument(local, borrow);
            let rules = LoanRules::of(self.source.program());
            let adjusted = AdjustedArgument::new(&argument, parameter, &rules);
            let mut graph = ControlFlowGraph::default();
            let mut loans = LoanTable::default();
            let passed = {
                let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
                let held = Holdings::from(HeldValue::of(Self::binding_of(&argument)));
                adjusted.passing.pass(
                    PassedArgument::new(adjusted.passed, held, &PossibleHoldings),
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
                takes_the_place: adjusted.passing.takes_the_place(),
                accesses,
                passes_a_loan: passed.loans().next().is_some(),
                passes_its_own_holdings: passed.values().next().is_some(),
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
    fn a_loan_is_marked_when_its_parameter_may_copy_a_reference_out_of_it() {
        let fixture = PassingFixture::new();
        let nested = |depth| (0..depth).fold(Type::unit(), |ty, _| Type::shared(ty));
        let returned =
            |passed, taken| fixture.returns_a_lent_temporary(nested(passed), nested(taken));
        assert!(!returned(2, 1));
        assert!(returned(2, 2));
        assert!(returned(1, 1));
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
