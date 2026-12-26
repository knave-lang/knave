use super::evaluated_paths::EvaluatedPaths;
use super::region::Region;
use super::region_form::{Head, RegionForm};
use super::region_stack::RegionStack;

pub(super) struct RegionEnding<'s, 't> {
    stack: &'s mut RegionStack<'t>,
}

impl<'s, 't> RegionEnding<'s, 't> {
    pub fn new(stack: &'s mut RegionStack<'t>) -> Self {
        Self { stack }
    }

    pub fn close(&mut self, closer: char) {
        while !self.closes_the_last(closer) && self.stack.end_last().is_some() {}
        self.end_arm();
        if self.stack.end_last() == Some(RegionForm::ArmBlock) {
            self.end_arm();
        }
    }

    pub fn close_before_an_else(&mut self, closer: char) {
        while !self.closes_the_last(closer) && self.stack.end_last().is_some() {}
        if let Some((region, paths)) = self.last_with(|form| form == RegionForm::Branch) {
            region.form = RegionForm::Head(Head::Else);
            region.closer = None;
            region.paths.restart(paths);
        } else {
            self.stack.end_last();
        }
    }

    pub fn start_arm(&mut self) {
        self.end_expressions();
        if let Some((region, _)) = self.last_with(|form| form == RegionForm::Arm) {
            region.paths.end_at_the_entry();
        }
        if let Some((region, _)) = self.last_with(|form| form == RegionForm::Pattern) {
            region.form = RegionForm::Arm;
        }
    }

    pub fn end_argument(&mut self) {
        self.end_expressions();
        self.end_arm();
        if let Some((region, paths)) = self.stack.last()
            && let RegionForm::Macro {
                arguments_left: 1..,
            } = region.form
        {
            region.form = region.form.after_a_macro_argument();
            region.paths.enter(paths);
        }
    }

    pub fn end_statement(&mut self) {
        self.end_expressions();
        while (self.last_with(|form| matches!(form, RegionForm::Head(_)))).is_some() {
            self.stack.end_last();
        }
    }

    pub fn end_expressions(&mut self) {
        while self
            .last_with(RegionForm::ends_with_its_expression)
            .is_some()
        {
            self.stack.end_last();
        }
    }

    fn closes_the_last(&mut self, closer: char) -> bool {
        (self.stack.last()).is_none_or(|(region, _)| region.closer == Some(closer))
    }

    fn end_arm(&mut self) {
        if let Some((region, paths)) = self.last_with(|form| form == RegionForm::Arm) {
            region.paths.restart(paths);
            region.form = RegionForm::Pattern;
        }
    }

    fn last_with(
        &mut self,
        matches: impl Fn(RegionForm) -> bool,
    ) -> Option<(&mut Region<'t>, &mut EvaluatedPaths)> {
        (self.stack.last()).filter(|(region, _)| matches(region.form))
    }
}
