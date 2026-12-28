use super::template_expression::TemplateExpression;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunningArguments {
    positions: Vec<usize>,
}

impl RunningArguments {
    pub(super) fn of(expression: &TemplateExpression) -> Self {
        let mut running = Self::default();
        running.collect(expression);
        running
    }

    pub fn in_order(&self) -> &[usize] {
        &self.positions
    }

    fn collect(&mut self, expression: &TemplateExpression) {
        if let TemplateExpression::Placeholder(position) = expression {
            self.positions.push(*position);
        }
        for part in Self::parts_that_always_run(expression) {
            self.collect(part);
        }
    }

    pub(super) fn parts_that_always_run<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Vec<&'e TemplateExpression<'t>> {
        match expression {
            TemplateExpression::Binary(operator, left, _) if operator.short_circuits() => {
                vec![left]
            }
            TemplateExpression::Assignment(_, place, value) => vec![value, place],
            TemplateExpression::If(first, ..) | TemplateExpression::Match(first, _) => vec![first],
            TemplateExpression::Closure(_) => Vec::new(),
            TemplateExpression::Macro(_, arguments) => arguments.iter().flatten().collect(),
            _ => expression.children(),
        }
    }

    pub(super) fn parts_that_may_not_run<'e, 't>(
        expression: &'e TemplateExpression<'t>,
    ) -> Vec<&'e TemplateExpression<'t>> {
        let always_run = Self::parts_that_always_run(expression);
        (expression.children().into_iter())
            .filter(|part| {
                !always_run
                    .iter()
                    .any(|running| std::ptr::eq(*running, *part))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ParsedTemplate;

    #[test]
    fn finds_the_arguments_that_always_run() {
        for (text, positions) in [
            ("{0} + {1}", vec![0, 1]),
            ("max({1}, {0})", vec![1, 0]),
            ("{0} + {1} * {0}", vec![0, 1, 0]),
            ("{0} = {1}", vec![1, 0]),
            ("{0} && {1}", vec![0]),
            ("{0} || {1}", vec![0]),
            ("if {0} {{ {1} }} else {{ {2} }}", vec![0]),
            ("match {0} {{ 1 => {1}, _ => {2} }}", vec![0]),
            ("run(|| {0})", vec![]),
            ("vec![{0}, {1}]", vec![0, 1]),
            ("std::format!(\"{{}}\", &{0})", vec![0]),
            ("my::vec![{0}]", vec![]),
            ("std::debug_assert!({0})", vec![]),
            ("lazy!({0})", vec![]),
            ("a::b::vec![{0}]", vec![]),
            ("vec![{0}; {1}]", vec![0, 1]),
            ("[{0}; {1}][{2}]", vec![0, 1, 2]),
            ("vec![|| {0}]", vec![]),
            ("{{ bail!(); {0} }}", vec![]),
            ("{{ let x = vec![bail!(); 2]; {0} }}", vec![]),
            ("max({0}, bail!())", vec![]),
        ] {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let running = template.operation().running_arguments();
            assert_eq!(running.positions, positions, "{text}");
        }
    }
}
