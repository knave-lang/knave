use super::assigned_arguments::AssignedArguments;
use super::early_exit::EarlyExit;
use super::possible_arguments::PossibleArguments;
use super::running_arguments::RunningArguments;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;
use super::template_lexemes::TemplateLexemes;
use super::template_parser::TemplateParser;
use super::unread_template::UnreadTemplate;

#[derive(Default)]
pub struct EvaluationOrder {
    mentioned: Vec<usize>,
    running: Vec<usize>,
    possible_uses: Vec<usize>,
    assignments: Vec<AssignedArguments>,
}

impl EvaluationOrder {
    pub fn of(template: &ParsedTemplate) -> Self {
        let lexemes = TemplateLexemes::of(template.pieces());
        let unread = UnreadTemplate::new(lexemes.in_order());
        let mentioned = unread.arguments();
        match TemplateParser::parse_with_exits(lexemes.in_order()) {
            Ok(expression) => EvaluationWalk::new(mentioned).through(&expression),
            Err(_) if unread.may_skip_an_argument() => Self::default(),
            Err(_) => Self {
                assignments: vec![AssignedArguments::anywhere_in(&mentioned)],
                running: mentioned.clone(),
                mentioned,
                ..Self::default()
            },
        }
    }

    pub fn runs_once(&self, argument: usize) -> bool {
        let mentions = (self.mentioned.iter()).filter(|mentioned| **mentioned == argument);
        self.running.contains(&argument) && mentions.count() == 1
    }

    pub fn names(&self, argument: usize) -> bool {
        self.mentioned.contains(&argument)
    }

    pub fn overtakes(&self, earlier: usize, later: usize) -> bool {
        (self.assignments.iter()).any(|assignment| assignment.overtakes(earlier, later))
    }

    pub fn assigns_before_any_use(&self, place: usize, value: usize) -> bool {
        let first_use = (self.possible_uses.iter()).find(|used| [place, value].contains(used));
        first_use == Some(&value) && self.overtakes(place, value)
    }
}

struct EvaluationWalk {
    order: EvaluationOrder,
    may_have_left: bool,
}

impl EvaluationWalk {
    fn new(mentioned: Vec<usize>) -> Self {
        Self {
            order: EvaluationOrder {
                mentioned,
                ..EvaluationOrder::default()
            },
            may_have_left: false,
        }
    }

    fn through(mut self, template: &TemplateExpression) -> EvaluationOrder {
        self.visit(template);
        self.order
    }

    fn visit(&mut self, expression: &TemplateExpression) {
        if self.may_have_left {
            return;
        }
        if let TemplateExpression::Placeholder(position) = expression {
            self.order.running.push(*position);
            self.order.possible_uses.push(*position);
        }
        match expression {
            TemplateExpression::Assignment(_, place, value) => self.visit_assignment(place, value),
            _ => self.visit_parts(expression),
        }
        let assignment = AssignedArguments::of(expression, &self.order.mentioned);
        self.order.assignments.extend(assignment);
        self.may_have_left |= EarlyExit::may_leave_the_template(expression);
    }

    fn visit_assignment(&mut self, place: &TemplateExpression, value: &TemplateExpression) {
        self.visit(value);
        self.may_have_left = false;
        self.visit(place);
    }

    fn visit_parts(&mut self, expression: &TemplateExpression) {
        for part in RunningArguments::parts_that_always_run(expression) {
            self.visit(part);
        }
        for part in RunningArguments::parts_that_may_not_run(expression) {
            let uses = PossibleArguments::among(&self.order.mentioned).of(part);
            self.order.possible_uses.extend(uses);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EvaluationOrder;
    use crate::core::ParsedTemplate;

    struct OrderFixture;

    impl OrderFixture {
        const POSITIONS: std::ops::Range<usize> = 0..4;

        fn order(text: &str) -> EvaluationOrder {
            EvaluationOrder::of(&ParsedTemplate::parse(text).expect("a valid template"))
        }

        fn overtaken(text: &str) -> Vec<(usize, usize)> {
            let order = Self::order(text);
            Self::POSITIONS
                .flat_map(|earlier| Self::POSITIONS.map(move |later| (earlier, later)))
                .filter(|(earlier, later)| order.overtakes(*earlier, *later))
                .collect()
        }

        fn running(text: &str) -> Vec<usize> {
            let order = Self::order(text);
            (Self::POSITIONS)
                .filter(|position| order.runs_once(*position))
                .collect()
        }
    }

    #[test]
    fn an_assigned_value_overtakes_the_arguments_of_its_place() {
        for (text, overtaken) in [
            ("{0}[{1}] = {2}", vec![(0, 2), (1, 2)]),
            ("{0}[{index 1}] += {2}", vec![(0, 2), (1, 2)]),
            (
                "{0}[{1}] = max({2}, {3})",
                vec![(0, 2), (0, 3), (1, 2), (1, 3)],
            ),
            ("*{0}.entry({1}).or_default() = {2}", vec![(0, 2), (1, 2)]),
            ("{{ {0}[{1}] = {2}; {3} }}", vec![(0, 2), (1, 2)]),
            (
                "{0} = {{ {1}[{2}] = {3}; 1 }}",
                vec![(0, 1), (0, 2), (0, 3), (1, 3), (2, 3)],
            ),
        ] {
            assert_eq!(OrderFixture::overtaken(text), overtaken, "{text}");
        }
    }

    #[test]
    fn an_exit_after_an_assignment_starts_changes_nothing() {
        for text in [
            "{0}[..][{1}] = {2}",
            "{0}[{1}] = [{2}; 1][0]",
            "{0}[{1}] = vec![{2}; 1][0]",
            "{0}[{1}] = Some({2})?",
            "{0}[{1}] = vec![{2}][0]",
            "{0}[{1}] = if true {{ {2} }} else {{ 0 }}",
            "{{ {0}[{1}] = {2}; assert!(true); }}",
            "{{ {0}[{1}] = {2}; return; }}",
            "return {0}[{1}] = {2}",
            "{{ let leave = |x| {{ return x; }}; {0}[{1}] = leave({2}); }}",
        ] {
            assert_eq!(OrderFixture::overtaken(text), [(0, 2), (1, 2)], "{text}");
        }
    }

    #[test]
    fn an_assigned_value_in_an_unknown_macro_may_run_each_argument() {
        for text in ["{0}[{1}] = check!({2})", "{0}[{1}] = vec![check!({2})][0]"] {
            let overtaken = OrderFixture::overtaken(text);
            assert_eq!(overtaken, [(0, 1), (0, 2), (1, 2)], "{text}");
        }
    }

    #[test]
    fn an_unread_text_that_runs_each_argument_may_overtake_each() {
        let text = "{{ let place: usize = {1}; {0}[place] = {2}; }}";
        assert_eq!(OrderFixture::overtaken(text), [(0, 1), (0, 2), (1, 2)]);
        assert_eq!(OrderFixture::running(text), [0, 1, 2]);
    }

    #[test]
    fn no_argument_is_overtaken_outside_an_assignment_that_always_runs() {
        for text in [
            "{0}.insert({1}, {2})",
            "{0}[{1}] == {2}",
            "{{ let value = {1}; {0} + value }}",
            "{2}[{1}] = {0}",
            "if {0} {{ {1}[{2}] = {3} }}",
            "{0}.each(|| {1} = {2})",
            "{0}[{1}] = stringify!({2})",
            "{{ bail!(); {0}[{1}] = {2}; }}",
            "{{ if {3} {{ return; }} {0}[{1}] = {2}; }}",
            "{{ Some(1)?; {0}[{1}] = {2}; }}",
            "for _ in 0..2 {{ {0}[{1}] = {2} }}",
        ] {
            assert!(OrderFixture::overtaken(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_value_is_assigned_before_any_use_of_the_place_it_is_assigned_to() {
        for text in [
            "{0}[0] = {1}",
            "*{0} += {1}",
            "{0}[0] = {1} + {0}.len()",
            "{{ let one = 1; {0}[0] = {1}; {0}.push(2); }}",
        ] {
            assert!(
                OrderFixture::order(text).assigns_before_any_use(0, 1),
                "{text}"
            );
        }
    }

    #[test]
    fn a_value_beside_an_earlier_use_or_another_place_is_not_assigned_first() {
        for text in [
            "{{ let last = {0}.pop(); let other = {1}; last.unwrap_or(other) }}",
            "{0}.drain(..={index 1}).count()",
            "{{ {0}.push(5); w[0] = {1}; }}",
            "{{ *{0} += 1; *{0} = {1}; }}",
            "{{ if go {{ {0}.push(5); }} {0}[0] = {1}; }}",
            "{{ let grow = || {0}.push(5); {0}[0] = {1}; }}",
            "{0}[0] = {0}.len() + {1}",
            "{{ let one: usize = 1; {0}[one] = {1}; }}",
        ] {
            assert!(
                !OrderFixture::order(text).assigns_before_any_use(0, 1),
                "{text}"
            );
        }
    }

    #[test]
    fn an_argument_runs_once_outside_a_branch_and_before_a_possible_exit() {
        for (text, running) in [
            ("{{ log({1}); {0}[{2}] = {3}; }}", vec![0, 1, 2, 3]),
            ("{{ if {0} {{ log({1}) }}; {2} }}", vec![0, 2]),
            ("{{ {0}[{1}] = {2}; check!(); {3} }}", vec![0, 1, 2]),
            ("{0} + return", vec![0]),
            ("{0}[{1}] = Some({2})?", vec![0, 1, 2]),
            ("{{ {0}[{1}] = check!({2}); {3} }}", vec![0, 1]),
            ("{{ {0}[Some({1})?] = {2}; {3} }}", vec![0, 1, 2]),
            ("for _ in 0..{0} {{ {1} }}", vec![]),
            ("{0} + {1} * {0}", vec![1]),
            ("{{ log({1}); if {0} {{ log({1}) }} }}", vec![0]),
            ("{{ let sum: i64 = {0} + {1}; sum + {0} }}", vec![1]),
        ] {
            assert_eq!(OrderFixture::running(text), running, "{text}");
        }
    }
}
