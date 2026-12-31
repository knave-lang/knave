use crate::core::lexeme::Lexeme;
use crate::core::template_lexer::TemplateLexer;
use crate::core::{ParsedTemplate, Piece};

pub struct BlockTemplate;

impl BlockTemplate {
    const OPENING: Lexeme<'static> = Lexeme::Symbol('{');

    pub fn opens(template: &ParsedTemplate) -> bool {
        match template.pieces().first() {
            Some(Piece::Literal(text)) => {
                TemplateLexer::default().lex(text).first() == Some(&Self::OPENING)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BlockTemplate;
    use crate::core::ParsedTemplate;

    struct BlockFixture;

    impl BlockFixture {
        fn opens(text: &str) -> bool {
            BlockTemplate::opens(&ParsedTemplate::parse(text).expect("a valid template"))
        }
    }

    #[test]
    fn a_block_opens_a_template_that_goes_on_after_it() {
        for text in [
            "{{ {0} }}",
            "{{ let d = {0}; d }}.max(1)",
            "{{ {0} }} as i64",
        ] {
            assert!(BlockFixture::opens(text), "{text}");
        }
    }

    #[test]
    fn a_block_outside_the_parsed_subset_opens_its_template() {
        for text in [
            "{{ for _ in 0..3 {{}} {0} }}",
            "{{ let f = {0}; move || f() }}",
        ] {
            assert!(BlockFixture::opens(text), "{text}");
        }
    }

    #[test]
    fn a_later_block_opens_no_template() {
        for text in [
            "{0}",
            "f({{ {0} }})",
            "{0}.map(|x| {{ x }})",
            "vec![{0}]",
            "",
        ] {
            assert!(!BlockFixture::opens(text), "{text}");
        }
    }
}
