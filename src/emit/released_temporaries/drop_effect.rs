use crate::emit::carried_step::PlaceUse;
use crate::emit::owner_rules::OwnerRules;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct DropEffect<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> DropEffect<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn is_absent_from(self, temporary: &TypedExpr) -> bool {
        !self.may_follow(temporary, PlaceUse::Read)
    }

    pub fn parts_with_one(self, temporary: &TypedExpr) -> impl Iterator<Item = &TypedExpr> {
        (temporary.children().into_iter())
            .filter(|part| !matches!(part.kind, TypedExprKind::Leaf(_)))
            .filter(move |part| self.may_follow(part, PlaceUse::of_a_part(temporary)))
    }

    fn may_follow(self, temporary: &TypedExpr, place_use: PlaceUse) -> bool {
        !self.rules.drops_plainly(&temporary.ty) || self.is_lent_by(temporary, place_use)
    }

    fn is_lent_by(self, temporary: &TypedExpr, place_use: PlaceUse) -> bool {
        (place_use.lends(temporary) || self.rules.program().type_holds_borrow(&temporary.ty))
            && self.parts_with_one(temporary).next().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::DropEffect;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;

    struct EffectFixture;

    impl EffectFixture {
        const SOURCE: &'static str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type size-of (fn ((ref file)) int))
            (defn size-of (_) 1)
            (type borrowed-file (fn () unit))
            (defn borrowed-file ()
              (local lent (pair (ref (make-file)) 1))
              (println (second lent)))
            (type text-of-a-size (fn () unit))
            (defn text-of-a-size ()
              (local text (str (size-of (ref (make-file))) \"b\"))
              (println text))
            (defn main ()
              (do
                (borrowed-file)
                (text-of-a-size)))";

        fn has_none(function: &str, temporary: &str) -> bool {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, program.definition(function));
            let path = program.path_to(program.last_let_value(function), temporary);
            DropEffect::new(&rules).is_absent_from(path[path.len() - 1])
        }
    }

    #[test]
    fn a_pair_that_borrows_a_new_file_drops_the_file() {
        assert!(!EffectFixture::has_none(
            "borrowed-file",
            "(pair (ref (make-file)) 1)"
        ));
    }

    #[test]
    fn a_text_that_only_reads_a_file_drops_plainly() {
        assert!(EffectFixture::has_none(
            "text-of-a-size",
            "(size-of (ref (make-file)))"
        ));
    }
}
