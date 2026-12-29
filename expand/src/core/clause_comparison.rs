use std::borrow::Cow;
use std::collections::BTreeSet;

use super::ArgumentPositions;
use super::argument_passing::ArgumentPassing;
use super::clause_passing::ClausePassing;
use super::listed_arguments::ListedArguments;
use super::passing_allowance::PassingAllowance;
use super::passing_difference::{PassingAspect, PassingDifference};
use super::passing_relaxation::PassingRelaxation;
use super::template::ParsedTemplate;
use super::template_operation::TemplateOperation;

#[derive(Default)]
struct OperandChanges {
    new: Vec<usize>,
    dropped: Vec<usize>,
}

pub struct ClauseComparison<'t> {
    template: &'t ParsedTemplate,
    clause: &'t ParsedTemplate,
    allowance: &'t PassingAllowance,
    template_operation: TemplateOperation<'t>,
    clause_operation: TemplateOperation<'t>,
}

impl<'t> ClauseComparison<'t> {
    pub fn new(
        template: &'t ParsedTemplate,
        clause: &'t ParsedTemplate,
        allowance: &'t PassingAllowance,
    ) -> Self {
        Self {
            template,
            clause,
            allowance,
            template_operation: template.operation(),
            clause_operation: clause.operation(),
        }
    }

    pub fn passing(&self) -> Result<ClausePassing, PassingDifference> {
        if Self::is_unread(&self.template_operation) {
            return Err(PassingDifference::UnreadTemplate);
        }
        if Self::is_unread(&self.clause_operation) {
            return Err(PassingDifference::UnreadClause);
        }
        match self.compared_under(&self.allowance.exact()) {
            Ok(dropped) if !self.skips_the_template_call() => Ok(dropped),
            Ok(_) => self.relaxed_if_plain(),
            Err(difference) if self.relaxes(difference) => self.relaxed_if_plain(),
            Err(difference) => Err(difference),
        }
    }

    fn is_unread(operation: &TemplateOperation) -> bool {
        operation.expression().is_err()
    }

    fn relaxed_if_plain(&self) -> Result<ClausePassing, PassingDifference> {
        if !self.clause_operation.is_pure() {
            return Err(PassingDifference::ImpureClause);
        }
        self.compared_under(self.allowance)
    }

    fn relaxes(&self, difference: PassingDifference) -> bool {
        matches!(difference, PassingDifference::Argument(argument, PassingAspect::Operand)
            if self.allowance.may_differ_as_operand(argument))
    }

    fn skips_the_template_call(&self) -> bool {
        self.template_operation.calls() && !self.clause_operation.calls()
    }

    fn compared_under(
        &self,
        allowance: &PassingAllowance,
    ) -> Result<ClausePassing, PassingDifference> {
        let mut dropped = Vec::new();
        let mut operands = OperandChanges::default();
        for argument in self.unlisted_arguments() {
            let template = self.template_matching_clause(argument, allowance)?;
            let unborrowed = matches!(template, Cow::Owned(_));
            if unborrowed && !allowance.passes_shared_reference(argument) {
                dropped.push(argument);
            }
            if allowance.may_differ_as_operand(argument) {
                self.record_operand_change(argument, &template, &mut operands);
            }
        }
        match self.call_difference() {
            Some(difference) => Err(difference),
            None => Ok(ClausePassing {
                dropped_borrows: ArgumentPositions::new(dropped),
                new_operands: ArgumentPositions::new(operands.new),
                dropped_operands: ArgumentPositions::new(operands.dropped),
            }),
        }
    }

    fn unlisted_arguments(&self) -> BTreeSet<usize> {
        let in_template = ListedArguments::of(self.template);
        let in_clause = ListedArguments::of(self.clause);
        (self.template.placeholders())
            .chain(self.clause.placeholders())
            .filter(|argument| !(in_template.contains(argument) && in_clause.contains(argument)))
            .collect()
    }

    fn record_operand_change(
        &self,
        argument: usize,
        template: &ParsedTemplate,
        operands: &mut OperandChanges,
    ) {
        let in_template = ArgumentPassing::of(template, argument);
        let in_clause = ArgumentPassing::of(self.clause, argument);
        if in_template.becomes_operand_in(&in_clause) {
            operands.new.push(argument);
        }
        if in_template.stops_being_operand_in(&in_clause) {
            operands.dropped.push(argument);
        }
    }

    fn template_matching_clause(
        &self,
        argument: usize,
        allowance: &PassingAllowance,
    ) -> Result<Cow<'t, ParsedTemplate>, PassingDifference> {
        let relaxation = allowance.relaxation(argument);
        let in_clause = self.compared(self.clause, argument, relaxation);
        let in_template = self.compared(self.template, argument, relaxation);
        let Some(aspect) = in_template.differing_aspect(&in_clause) else {
            return Ok(Cow::Borrowed(self.template));
        };
        let unborrowed = self.template.without_written_borrow(argument);
        let remaining = self
            .compared(&unborrowed, argument, relaxation)
            .differing_aspect(&in_clause);
        if let Some(remaining) = remaining {
            let reported = if in_template.differs_as_operand(&in_clause) {
                remaining
            } else {
                aspect
            };
            return Err(PassingDifference::Argument(argument, reported));
        }
        Ok(Cow::Owned(unborrowed))
    }

    fn compared<'p>(
        &self,
        template: &'p ParsedTemplate,
        argument: usize,
        relaxation: PassingRelaxation,
    ) -> ArgumentPassing<'p> {
        ArgumentPassing::of(template, argument).relaxed(relaxation)
    }

    fn call_difference(&self) -> Option<PassingDifference> {
        let calls_only_in_clause =
            self.clause_operation.calls() && !self.template_operation.calls();
        calls_only_in_clause.then_some(PassingDifference::CallOnlyInClause)
    }
}

#[cfg(test)]
mod tests {
    use super::ClauseComparison;
    use crate::core::{
        ArgumentPositions, ClausePassing, ParsedTemplate, PassingAllowance, PassingAspect,
        PassingDifference,
    };

    struct ComparisonFixture;

    impl ComparisonFixture {
        fn compared_arguments(template: &str, clause: &str) -> Vec<usize> {
            let template = ParsedTemplate::parse(template).expect("a valid template");
            let clause = ParsedTemplate::parse(clause).expect("a valid template");
            let allowance =
                PassingAllowance::new(ArgumentPositions::default(), ArgumentPositions::default());
            let comparison = ClauseComparison::new(&template, &clause, &allowance);
            comparison.unlisted_arguments().into_iter().collect()
        }

        fn difference(template: &str, clause: &str) -> Option<PassingDifference> {
            Self::passing(template, clause).err()
        }

        fn new_operands(template: &str, clause: &str) -> Vec<usize> {
            let passing = Self::passing(template, clause).expect("the clause passes");
            passing.new_operands.arguments().collect()
        }

        fn dropped_operands(template: &str, clause: &str) -> Vec<usize> {
            let passing = Self::passing(template, clause).expect("the clause passes");
            passing.dropped_operands.arguments().collect()
        }

        fn passing(template: &str, clause: &str) -> Result<ClausePassing, PassingDifference> {
            let template = ParsedTemplate::parse(template).expect("a valid template");
            let clause = ParsedTemplate::parse(clause).expect("a valid template");
            let allowance = PassingAllowance::new(
                ArgumentPositions::default(),
                ArgumentPositions::new(vec![0]),
            );
            ClauseComparison::new(&template, &clause, &allowance).passing()
        }
    }

    #[test]
    fn records_each_argument_that_becomes_an_operand() {
        assert_eq!(
            ComparisonFixture::new_operands("crate::rt::is_even({0})", "{0} % 2 == 0"),
            vec![0]
        );
        assert_eq!(
            ComparisonFixture::new_operands("{0} % 2 == 0", "{0} % 2 == 0"),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn records_each_argument_that_stops_being_an_operand() {
        let (template, clause) = (
            "std::convert::identity({0} + 1)",
            "std::convert::identity({0})",
        );
        assert_eq!(
            ComparisonFixture::dropped_operands(template, clause),
            vec![0]
        );
        assert_eq!(
            ComparisonFixture::new_operands(template, clause),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn keeps_a_shared_reference_receiver_where_the_clause_skips_the_call() {
        let template = ParsedTemplate::parse("crate::rt::first_of({0})").expect("a valid template");
        let clause = ParsedTemplate::parse("{0}.0").expect("a valid template");
        let allowance = PassingAllowance::new(
            ArgumentPositions::new(vec![0]),
            ArgumentPositions::new(vec![0]),
        );
        assert!(
            ClauseComparison::new(&template, &clause, &allowance)
                .passing()
                .is_ok()
        );
    }

    #[test]
    fn reports_an_impure_clause_that_drops_an_operand_as_impure() {
        assert_eq!(
            ComparisonFixture::difference("{0} == 0", "{{ ({0}, _) = (7, 0); true }}"),
            Some(PassingDifference::ImpureClause)
        );
    }

    #[test]
    fn lets_a_plain_clause_make_an_argument_an_operand() {
        assert_eq!(
            ComparisonFixture::difference("crate::rt::is_even({0})", "{0} % 2 == 0"),
            None
        );
    }

    #[test]
    fn refuses_a_relaxed_clause_that_is_not_a_plain_expression() {
        assert_eq!(
            ComparisonFixture::difference(
                "crate::rt::is_even({0})",
                "{{ ({0}, _) = (7, 0); true }}"
            ),
            Some(PassingDifference::ImpureClause)
        );
    }

    #[test]
    fn compares_an_argument_that_may_not_become_an_operand_exactly() {
        assert_eq!(
            ComparisonFixture::difference("f({0}, {1})", "f({0}, {1} + 1)"),
            Some(PassingDifference::Argument(1, PassingAspect::Operand))
        );
    }

    #[test]
    fn compares_block_templates_through_the_parser() {
        for (template, clause, difference) in [
            (
                "{{ match 0 {{ _ => {1}.is_empty() }} }}",
                "{{ {1}.is_empty() }}",
                None,
            ),
            (
                "{{ {1}.is_empty() }}",
                "{{ match 0 {{ _ => {1}.is_empty() }} }}",
                None,
            ),
            (
                "{{ *{1} += 1; match {0} {{ ref mut r => *r += 1 }}; true }}",
                "{{ *{1} += 1; crate::rt::is_even({0}) }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            ("{{ let x = {0}; x + 1 }}", "{0} + 1", None),
            ("if true {{ {0} * 2 }} else {{ 0 }}", "{0} * 2", None),
            (
                "{{ let x = {0}; x + 1 }}",
                "std::convert::identity({0})",
                Some(PassingDifference::CallOnlyInClause),
            ),
            (
                "if {0} == {1} {{ true }} else {{ false }}",
                "std::mem::drop(({0}, {1})) == ()",
                Some(PassingDifference::Argument(1, PassingAspect::Operand)),
            ),
            (
                "{0} + 0",
                "{{ let r = &mut {0}; *r += 1; *r }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let r = &mut {0}; *r += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let p = &raw mut {0}; unsafe {{ *p += 1 }}; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ {0}.0 += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ {0}.0 = 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ {0}.0.1 = 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ ({0}).0 += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ ({0})[0] += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ ({0}) += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ {0} = 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ *{0} = 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let r = &mut {0}.0; *r += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let r = &mut ({0}).0; *r += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let r = &raw mut {0}.0; unsafe {{ *r += 1 }}; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let ref mut r = {0}; *r += 1; 1 }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ match {0} {{ ref mut r => {{ *r += 1; 1 }} }} }}",
                Some(PassingDifference::Argument(0, PassingAspect::Borrow)),
            ),
            ("{{ {0}.0 += 1; 1 }}", "{{ ({0}).0 += 1; 1 }}", None),
            (
                "{{ let _ = {0}; 1 }}",
                "{{ let mut y = {0}; y += 1; 1 }}",
                None,
            ),
            (
                "{{ let r = &mut {0}; *r += 1; 1 }}",
                "{{ let r = &mut ({0}); *r += 1; 1 }}",
                None,
            ),
            (
                "{{ let x = {0}; x + 1 }}",
                "{{ {0}.max(1) }}",
                Some(PassingDifference::Argument(0, PassingAspect::Receiver)),
            ),
        ] {
            assert_eq!(
                ComparisonFixture::difference(template, clause),
                difference,
                "{template} against {clause}"
            );
        }
    }

    #[test]
    fn refuses_a_side_outside_the_parsed_subset() {
        for (template, clause, difference) in [
            (
                "{{ for _ in 0..3 {{}} {0} }}",
                "{0}",
                PassingDifference::UnreadTemplate,
            ),
            (
                "{0}",
                "{{ for _ in 0..3 {{}} {0} }}",
                PassingDifference::UnreadClause,
            ),
            (
                "{{ for _ in 0..3 {{}} {0} }}",
                "{{ for _ in 0..3 {{}} {0} }}",
                PassingDifference::UnreadTemplate,
            ),
        ] {
            assert_eq!(
                ComparisonFixture::difference(template, clause),
                Some(difference),
                "{template} against {clause}"
            );
        }
    }

    #[test]
    fn compares_no_argument_that_both_texts_list() {
        let compared = ComparisonFixture::compared_arguments("vec![{0}, {1}]", "&[{0}, {1}]");
        assert_eq!(compared, [0; 0]);
    }

    #[test]
    fn compares_each_argument_that_one_text_does_not_list() {
        let compared =
            ComparisonFixture::compared_arguments("vec![{0}, {1}, &{2}]", "&[{0}, &{1}, {2}]");
        assert_eq!(compared, [1, 2]);
    }
}
