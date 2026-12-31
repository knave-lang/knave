use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct ArgumentArrangement<'t> {
    template: &'t ParsedTemplate,
}

impl<'t> ArgumentArrangement<'t> {
    const TUPLE_SYMBOLS: &'static str = "(),. ";

    pub fn of(template: &'t ParsedTemplate) -> Self {
        Self { template }
    }

    pub fn is_the_whole_template(&self) -> bool {
        self.template
            .pieces()
            .iter()
            .all(Self::may_stand_in_a_tuple)
            && (self.template.operation().expression())
                .is_ok_and(|expression| !expression.any(&|node| !Self::arranges(node)))
    }

    fn may_stand_in_a_tuple(piece: &Piece) -> bool {
        match piece {
            Piece::Placeholder { .. } => true,
            Piece::Literal(text) => text.chars().all(Self::is_tuple_syntax),
            _ => false,
        }
    }

    fn is_tuple_syntax(character: char) -> bool {
        character.is_ascii_digit() || Self::TUPLE_SYMBOLS.contains(character)
    }

    fn arranges(node: &TemplateExpression) -> bool {
        matches!(
            node,
            TemplateExpression::Placeholder(_)
                | TemplateExpression::Literal(_)
                | TemplateExpression::Field(_)
                | TemplateExpression::Group(_)
                | TemplateExpression::Tuple(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentArrangement;
    use crate::core::ParsedTemplate;

    struct ArrangementFixture;

    impl ArrangementFixture {
        fn only_arranges_arguments(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            ArgumentArrangement::of(&template).is_the_whole_template()
        }
    }

    #[test]
    fn a_tuple_or_a_part_of_an_argument_only_arranges_arguments() {
        for text in ["{0}", "({0})", "({0}, {1})", "({0}, 1)", "({0}.1, {1})"] {
            assert!(ArrangementFixture::only_arranges_arguments(text), "{text}");
        }
    }

    #[test]
    fn a_template_that_calls_or_borrows_does_more_than_arrange_its_arguments() {
        for text in [
            "f({0})",
            "{1}({0})",
            "({0}.len(), 1)",
            "vec![{0}]",
            "&{0}[0]",
            "({0}, {name target})",
            "{0} {1}",
        ] {
            assert!(!ArrangementFixture::only_arranges_arguments(text), "{text}");
        }
    }
}
