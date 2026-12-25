use super::passing::SharedGroup;
use super::templates::TemplateBorrows;
use super::typed::TypedExpr;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub(super) struct CalleeBorrows<'a> {
    callee: Option<&'a TypedExpr>,
    templates: &'a TemplateBorrows,
}

impl<'a> CalleeBorrows<'a> {
    pub(super) fn new(callee: Option<&'a TypedExpr>, templates: &'a TemplateBorrows) -> Self {
        Self { callee, templates }
    }

    pub(super) fn borrows_at(&self, position: usize) -> bool {
        self.callee
            .is_some_and(|callee| self.templates.borrows(callee, position))
    }

    pub(super) fn reads_place_at(&self, position: usize) -> bool {
        self.callee.is_some_and(|callee| {
            self.templates.borrows(callee, position) || self.templates.receives(callee, position)
        })
    }

    pub(super) fn is_template(&self) -> bool {
        self.callee
            .is_some_and(|callee| self.templates.is_template(callee))
    }

    pub(super) fn function(&self) -> Option<BindingId> {
        self.callee?.kind.global()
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
    fn a_template_reads_the_place_of_an_argument_that_rust_borrows() {
        let fixture = PassingFixture::new();
        let callee = PassingFixture::template_call(PassingFixture::BORROWING_SECOND);
        assert!(fixture.callee_borrows(Some(&callee)).reads_place_at(1));
    }

    #[test]
    fn a_template_reads_the_place_of_a_method_receiver() {
        let fixture = PassingFixture::new();
        let callee = PassingFixture::template_call("{0}.max({1})");
        assert!(fixture.callee_borrows(Some(&callee)).reads_place_at(0));
    }

    #[test]
    fn a_template_takes_the_value_of_a_plain_argument() {
        let fixture = PassingFixture::new();
        let callee = PassingFixture::template_call("std::cmp::max({0}, {1})");
        assert!(!fixture.callee_borrows(Some(&callee)).reads_place_at(0));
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
