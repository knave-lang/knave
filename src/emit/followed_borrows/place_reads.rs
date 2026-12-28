use super::carried_step::PlaceUse;
use crate::core::FieldLabel;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::owner_rules::OwnerRules;
use crate::types::owners::WrittenBorrow;
use crate::types::{LentPlaces, Type, TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct PlaceReads<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> PlaceReads<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn read_a_place(self, value: &TypedExpr) -> bool {
        PlaceUse::is_a_field(value) || self.read_an_item(value)
    }

    pub fn read_an_item(self, value: &TypedExpr) -> bool {
        CalledTemplates::new(self.rules.program(), self.rules.plan()).read_an_item(value)
    }

    pub fn lend_a_field(self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => self
                .lent_places()
                .lends_field(&owner.ty, &label.name, &value.ty),
            _ => false,
        }
    }

    pub fn references_that_rust_leaves_out(self, value: &TypedExpr) -> usize {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.references_beyond_the_declared_field(&value.ty, (owner, label))
            }
            TypedExprKind::Deref(reference) => usize::from(self.borrows_an_item(reference)),
            _ => 0,
        }
    }

    fn borrows_an_item(self, reference: &TypedExpr) -> bool {
        WrittenBorrow::of(reference).is_some_and(|borrow| self.read_an_item(borrow.value()))
    }

    fn references_beyond_the_declared_field(
        self,
        read: &Type,
        (owner, label): (&TypedExpr, &FieldLabel),
    ) -> usize {
        (self.lent_places().declared_field(&owner.ty, &label.name)).map_or(0, |declared| {
            (read.reference_depth()).saturating_sub(declared.reference_depth())
        })
    }

    fn lent_places(self) -> LentPlaces<'p> {
        LentPlaces::new(self.rules.program())
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceReads;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;

    struct ReadFixture {
        program: TestProgram,
    }

    impl ReadFixture {
        const SOURCE: &'static str = "
            (defstruct label :text (ref str) :size int)
            (type same (where (a) (fn ((ref a)) (ref a))))
            (defn same (value) value)
            (type letters (fn ((ref str)) int))
            (defn letters (text) (len text))
            (defstruct (holder a) :held a)
            (type size-of (fn ((ref label)) int))
            (defn size-of (tag) (:size tag))
            (type held-label (fn ((ref label)) int))
            (defn held-label (tag) (local t (size-of (:held (->holder :held tag)))) t)
            (type owned-size (fn ((ref label)) int))
            (defn owned-size (tag) (local t (same (ref (:size tag)))) 1)
            (type copied-item (fn ((ref (vec (ref str)))) int))
            (defn copied-item (texts) (local t (letters (deref (ref (at texts 0))))) t)
            (type copied-call (fn ((ref label)) int))
            (defn copied-call (tag) (local t (same (deref (ref (same tag))))) (:size t))
            (type copied-out-of-a-call (fn ((ref (vec (ref str)))) int))
            (defn copied-out-of-a-call (texts) (local t (letters (deref (same (ref (at texts 0)))))) t)
            (defn main ())";

        fn references_left_out(function: &str) -> usize {
            let program = TestProgram::checked(Self::SOURCE);
            let fixture = Self { program };
            let plan = fixture.program.plan();
            let call = fixture.program.last_let_value(function);
            let rules = OwnerRules::new(fixture.program.program(), &plan, call);
            let argument = &TestProgram::arguments(call)[0];
            PlaceReads::new(&rules).references_that_rust_leaves_out(&argument.value)
        }
    }

    #[test]
    fn a_field_that_holds_a_borrow_leaves_out_the_borrow_of_the_field() {
        assert_eq!(ReadFixture::references_left_out("held-label"), 1);
        assert_eq!(ReadFixture::references_left_out("owned-size"), 0);
    }

    #[test]
    fn a_copied_item_leaves_out_the_borrow_of_the_item() {
        assert_eq!(ReadFixture::references_left_out("copied-item"), 1);
    }

    #[test]
    fn another_copy_leaves_nothing_out() {
        assert_eq!(ReadFixture::references_left_out("copied-call"), 0);
        assert_eq!(ReadFixture::references_left_out("copied-out-of-a-call"), 0);
    }
}
