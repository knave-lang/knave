use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_braces::TemplateBraces;
use super::template_expression::TemplateExpression;

pub struct EarlyDrops<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> EarlyDrops<'t> {
    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub fn include_temporaries_of(&self, argument: usize) -> bool {
        match self.template.operation().expression() {
            Ok(expression) => expression.any(&|node| Self::ends_a_statement(node, argument)),
            Err(_) => self.is_a_block(),
        }
    }

    fn ends_a_statement(node: &TemplateExpression, argument: usize) -> bool {
        match node {
            TemplateExpression::Block(items) => (items.split_last())
                .is_some_and(|(_, before)| before.iter().any(|item| Self::uses(item, argument))),
            _ => false,
        }
    }

    fn uses(node: &TemplateExpression, argument: usize) -> bool {
        match node.unwrapped() {
            TemplateExpression::Placeholder(index) => *index == argument,
            TemplateExpression::Field(owner) if owner.placeholder().is_some() => false,
            other => (other.children().into_iter()).any(|child| Self::uses(child, argument)),
        }
    }

    fn is_a_block(&self) -> bool {
        matches!(self.template.pieces().first(), Some(Piece::Literal(text))
            if text.trim_start().starts_with(TemplateBraces::OPEN))
    }
}

#[cfg(test)]
mod tests {
    use super::EarlyDrops;
    use crate::core::ParsedTemplate;

    struct DropsFixture;

    impl DropsFixture {
        fn drops_the_first_argument(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            EarlyDrops::of(&template).include_temporaries_of(0)
        }
    }

    #[test]
    fn a_statement_before_the_value_of_a_block_drops_what_it_borrows() {
        for text in [
            "{{ let q = {0}; q.1 }}",
            "{{ let q = ({0}, 1); q.0.1 }}",
            "unsafe {{ let q = {0}; q.1 }}",
            "f({{ let q = {0}; q.1 }})",
            "{{ let (a, b) = {0}; b }}",
        ] {
            assert!(DropsFixture::drops_the_first_argument(text), "{text}");
        }
    }

    #[test]
    fn a_value_outside_a_statement_keeps_what_it_borrows() {
        for text in [
            "{0}.1",
            "{{ {0}.1 }}",
            "{{ let q = {1}; {0}.1 }}",
            "{{ let b = {0}.1; b }}",
            "match {0} {{ (_, b) => b }}",
            "match {0} {{ q => q.1 }}",
        ] {
            assert!(!DropsFixture::drops_the_first_argument(text), "{text}");
        }
    }
}
