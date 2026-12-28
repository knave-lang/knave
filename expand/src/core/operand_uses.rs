use super::operand_use::OperandUse;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct OperandUses {
    written: Vec<OperandUse>,
    unwritten: OperandUse,
}

impl OperandUses {
    pub fn of(template: &ParsedTemplate) -> Self {
        let written = OperandUse::of_each(template);
        let unwritten = if Self::is_path(template) {
            OperandUse::Taken
        } else {
            OperandUse::Unevaluated
        };
        Self { written, unwritten }
    }

    fn is_path(template: &ParsedTemplate) -> bool {
        matches!(
            template.operation().expression(),
            Ok(TemplateExpression::Path(_))
        )
    }

    pub fn at(&self, position: usize) -> OperandUse {
        self.written
            .get(position)
            .copied()
            .unwrap_or(self.unwritten)
    }
}

#[cfg(test)]
mod tests {
    use super::OperandUses;
    use crate::core::{OperandUse, ParsedTemplate};

    struct UsesFixture;

    impl UsesFixture {
        fn at(text: &str, position: usize) -> OperandUse {
            OperandUses::of(&ParsedTemplate::parse(text).expect("a valid template")).at(position)
        }
    }

    #[test]
    fn a_path_takes_each_argument_that_its_signature_passes_by_value() {
        for path in [
            "Feeder::feed",
            "Feeder::r#move",
            "std::mem::drop",
            "std::mem::drop::<String>",
            "<String as Clone>::clone",
        ] {
            for position in [0, 1] {
                assert_eq!(UsesFixture::at(path, position), OperandUse::Taken, "{path}");
            }
        }
    }

    #[test]
    fn a_text_that_is_no_path_leaves_the_arguments_it_does_not_write() {
        for text in ["7", "{0}", "{0}.len()", "|x| x", "{{ loop {{}} }}"] {
            assert_eq!(UsesFixture::at(text, 1), OperandUse::Unevaluated, "{text}");
        }
    }
}
