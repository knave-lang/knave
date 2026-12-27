use super::{Code, Fragment};
use crate::core::{ParsedTemplate, Piece};

pub struct LeadingBlock;

impl LeadingBlock {
    const PREFIXES: [char; 4] = ['&', '*', '!', '-'];
    const CONTINUATIONS: [char; 2] = ['.', '?'];

    pub fn ends_a_statement(argument: &Code, template: &ParsedTemplate, position: usize) -> bool {
        let pieces = template.pieces();
        Self::opens(&argument.fragments)
            && Self::leads(&pieces[..position])
            && matches!(pieces.get(position + 1), Some(Piece::Literal(next)) if Self::starts_anew(next))
            && Self::is_written_by(argument)
    }

    fn leads(before: &[Piece]) -> bool {
        before.iter().all(|piece| {
            matches!(piece, Piece::Literal(text) if text.chars().all(|prefix| Self::PREFIXES.contains(&prefix)))
        })
    }

    pub fn is_written_by(code: &Code) -> bool {
        Self::opens(&code.fragments) && code.text().trim_end().ends_with('}')
    }

    fn starts_anew(next: &str) -> bool {
        let is_no_continuation = |first| !Self::CONTINUATIONS.contains(&first);
        next.trim_start().starts_with(is_no_continuation)
    }

    fn opens(fragments: &[Fragment]) -> bool {
        match fragments.first() {
            Some(Fragment::Text(text)) => {
                text.chars().find(|character| !character.is_whitespace()) == Some('{')
            }
            Some(Fragment::Indented(inner) | Fragment::Spanned(_, inner)) => Self::opens(inner),
            Some(Fragment::Newline) | None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LeadingBlock;
    use crate::core::ParsedTemplate;
    use crate::emit::fragment::Code;

    struct TemplateFixture;

    impl TemplateFixture {
        fn ends_a_statement(template: &str, position: usize, argument: &str) -> bool {
            let template = ParsedTemplate::parse(template).expect("a well-formed template");
            LeadingBlock::ends_a_statement(&Code::atom(argument), &template, position)
        }
    }

    #[test]
    fn a_block_ends_a_statement_only_before_what_can_start_another() {
        let block = |template| TemplateFixture::ends_a_statement(template, 0, "{ touch(); items }");
        assert!(block("{0}[0]"));
        assert!(block("{0} == 1"));
        assert!(!block("{0}.len()"));
        assert!(!block("{0}?"));
        assert!(!block("{0}"));
    }

    #[test]
    fn a_block_after_prefix_operators_ends_a_statement() {
        assert!(TemplateFixture::ends_a_statement("&{0}[0]", 1, "{ items }"));
        assert!(!TemplateFixture::ends_a_statement(
            "f({0}[0])",
            1,
            "{ items }"
        ));
    }

    #[test]
    fn only_a_whole_block_ends_a_statement() {
        let opens = |argument| TemplateFixture::ends_a_statement("{0}[0]", 0, argument);
        assert!(!opens("{ pair }.items"));
        assert!(!opens("Pair { items }"));
    }
}
