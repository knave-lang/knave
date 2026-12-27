use super::changed_place::ChangedPlace;
use super::pending_read::PendingRead;
use crate::core::BindingId;
use crate::ownership::{ArgumentChanges, LoanPlace};
use crate::types::{CopyRules, Type, TypedArgument, TypedExpr, TypedExprKind};

pub(super) struct OwnerReads<'e, 'c> {
    arguments: &'e [TypedArgument],
    copy: &'e CopyRules<'c>,
}

impl<'e, 'c> OwnerReads<'e, 'c> {
    pub(super) fn among(arguments: &'e [TypedArgument], copy: &'e CopyRules<'c>) -> Self {
        Self { arguments, copy }
    }

    pub(super) fn beside_a_tied_closure(&self) -> Option<Vec<PendingRead>> {
        let holds_a_tied_closure =
            (0..self.arguments.len()).any(|position| self.is_tied_closure(position));
        holds_a_tied_closure.then(|| self.before_the_call())?
    }

    fn is_tied_closure(&self, position: usize) -> bool {
        let closure = &self.arguments[position].value;
        let changes = ArgumentChanges::made_by(&self.arguments[position + 1..]);
        matches!(closure.kind, TypedExprKind::Fn(_))
            && (changes.meet_a_change_in(closure)
                || (changes.reads_in(closure).into_iter()).any(|read| !self.copy.is_copy(&read.ty)))
    }

    fn before_the_call(&self) -> Option<Vec<PendingRead>> {
        let owners = self.owners();
        let mut reads = Vec::new();
        for (position, argument) in self.arguments.iter().enumerate() {
            if ChangedPlace::of_argument(argument).is_none() {
                let changes = ArgumentChanges::made_by(std::slice::from_ref(argument));
                let places = self.places_of(&owners, &argument.value)?;
                if places.iter().any(|place| changes.reach(place)) {
                    return None;
                }
                reads.extend(Self::distinct(places).map(|place| (position, place)));
            }
        }
        let pending =
            |(position, place): (usize, &TypedExpr)| PendingRead::of_place(position, place.clone());
        Some(reads.into_iter().map(pending).collect())
    }

    fn owners(&self) -> Vec<BindingId> {
        (self.arguments.iter())
            .filter_map(|argument| ChangedPlace::of_argument(argument)?.root().place_root())
            .collect()
    }

    fn places_of<'v>(
        &self,
        owners: &[BindingId],
        value: &'v TypedExpr,
    ) -> Option<Vec<&'v TypedExpr>> {
        if (value.place_root()).is_some_and(|root| owners.contains(&root)) {
            return self.is_copied(&value.ty).then(|| vec![value]);
        }
        let places: Option<Vec<_>> = (value.children().into_iter())
            .map(|child| self.places_of(owners, child))
            .collect();
        Some(places?.concat())
    }

    fn is_copied(&self, ty: &Type) -> bool {
        !ty.is_reference() && self.copy.is_copy(ty)
    }

    fn distinct(places: Vec<&TypedExpr>) -> impl Iterator<Item = &TypedExpr> {
        let mut seen: Vec<LoanPlace> = Vec::new();
        places.into_iter().filter(move |place| {
            let place = LoanPlace::of(place).expect("an owner read is a place");
            let is_new = !seen.contains(&place);
            seen.push(place);
            is_new
        })
    }
}

#[cfg(test)]
mod tests {
    use super::OwnerReads;
    use crate::emit::test_program::TestProgram;
    use crate::types::CopyRules;

    struct OwnerFixture;

    impl OwnerFixture {
        const DEFINITIONS: &'static str = "(defstruct cat :age int :items (vec int))\n(defstruct dog :age int :items (vec int))\n(def push-sum! (rust \"{0}.push({1}() + {2})\" (fn ((mut (vec int)) (fn-mut () int) int) unit)))\n(defn main ()\n  (local c (->cat 1 (vec)))\n  (local d (->dog 1 (vec)))\n  (fill! c)\n  (fill! d))\n";
        const CHANGING_CLOSURE: &'static str = "(fn () (set! n 2) n)";

        fn reads_beside(closure: &str, later: &str) -> Option<usize> {
            let source = format!(
                "{}(defn fill! (x)\n  (local n 1)\n  (local r (push-sum! (:items x) {closure} {later}))\n  r)",
                Self::DEFINITIONS
            );
            let program = TestProgram::new(source.leak());
            let typed = program.program();
            let copy = CopyRules::new(&typed.declarations, &typed.generics);
            let arguments = TestProgram::arguments(program.last_let_value("fill!"));
            let reads = OwnerReads::among(arguments, &copy).beside_a_tied_closure();
            reads.map(|reads| reads.len())
        }
    }

    #[test]
    fn a_read_beside_a_closure_that_shares_a_change_runs_before_the_call() {
        let later = "(do (set! n 3) (:age x))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_field_that_one_argument_reads_twice_is_read_once() {
        let later = "(do (set! n 3) (+ (:age x) (:age x)))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, Some(1));
    }

    #[test]
    fn a_closure_that_shares_no_change_ties_nothing() {
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, "(:age x)");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_closure_that_reads_a_copied_local_ties_nothing() {
        let reads = OwnerFixture::reads_beside("(fn () n)", "(do (set! n 3) (:age x))");
        assert_eq!(reads, None);
    }

    #[test]
    fn a_read_that_is_not_copied_stays_in_its_argument() {
        let later = "(do (set! n 3) (len (:items x)))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, None);
    }

    #[test]
    fn a_read_of_a_field_that_its_argument_changes_stays_there() {
        let later = "(do (set! n 3) (set! (:age x) 5) (:age x))";
        let reads = OwnerFixture::reads_beside(OwnerFixture::CHANGING_CLOSURE, later);
        assert_eq!(reads, None);
    }
}
