use super::passing::SharedGroup;
use super::templates::TemplateBorrows;
use super::typed::TypedExpr;
use crate::core::BorrowedArguments;

#[derive(Clone)]
pub(super) struct CalleeBorrows {
    borrowed: BorrowedArguments,
}

impl CalleeBorrows {
    pub(super) fn new(callee: Option<&TypedExpr>, templates: &TemplateBorrows) -> Self {
        let borrowed = callee
            .map(|callee| templates.borrowed_arguments(callee))
            .unwrap_or_default();
        Self { borrowed }
    }

    pub(super) fn borrows_at(&self, position: usize) -> bool {
        self.borrowed.contains(position)
    }

    pub(super) fn borrows_every(&self, group: &SharedGroup) -> bool {
        group.positions().all(|position| self.borrows_at(position))
    }
}

#[cfg(test)]
mod tests {
    use crate::types::passing::PassingFixture;

    #[test]
    fn a_template_borrows_a_marked_position() {
        let fixture = PassingFixture::new();
        let callee = PassingFixture::template_call(PassingFixture::BORROWING_SECOND);
        assert!(fixture.callee_borrows(Some(&callee)).borrows_at(1));
    }

    #[test]
    fn a_template_does_not_borrow_an_unmarked_position() {
        let fixture = PassingFixture::new();
        let callee = PassingFixture::template_call(PassingFixture::BORROWING_SECOND);
        assert!(!fixture.callee_borrows(Some(&callee)).borrows_at(0));
    }

    #[test]
    fn a_template_borrowing_one_position_does_not_borrow_the_group() {
        let mut fixture = PassingFixture::new();
        let callee = PassingFixture::template_call(PassingFixture::BORROWING_SECOND);
        let group = fixture.shared_group(&[0, 0]);
        assert!(!fixture.callee_borrows(Some(&callee)).borrows_every(&group));
    }

    #[test]
    fn a_template_borrowing_every_position_borrows_the_group() {
        let mut fixture = PassingFixture::new();
        let callee = PassingFixture::template_call(PassingFixture::BORROWING_BOTH);
        let group = fixture.shared_group(&[0, 0]);
        assert!(fixture.callee_borrows(Some(&callee)).borrows_every(&group));
    }
}
