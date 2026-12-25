use crate::emit::fragment::Precedence;
use crate::emit::operator::RustText;

pub struct OuterForm<'t> {
    text: &'t str,
}

impl<'t> OuterForm<'t> {
    const UNARY_OPERATORS: [char; 4] = ['-', '!', '*', '&'];
    const BLOCK_START: &'static str = "{{";
    const BLOCK_END: &'static str = "}}";

    pub fn of(template: &'t str) -> Self {
        Self {
            text: template.trim(),
        }
    }

    pub fn precedence(&self) -> Precedence {
        if RustText::new(self.text).has_top_level_operator() {
            Precedence::Operator
        } else if self.text.starts_with(Self::UNARY_OPERATORS) {
            Precedence::Prefix
        } else if self.is_one_block() {
            Precedence::Braced
        } else {
            Precedence::Atom
        }
    }

    fn is_one_block(&self) -> bool {
        self.text
            .strip_prefix(Self::BLOCK_START)
            .and_then(|opened| opened.strip_suffix(Self::BLOCK_END))
            .is_some_and(|contents| RustText::new(contents).closes_every_delimiter())
    }
}

#[cfg(test)]
mod tests {
    use super::OuterForm;
    use crate::emit::fragment::Precedence;

    #[test]
    fn a_template_that_is_one_block_is_braced() {
        for template in ["{{ x = {0}; &x }}", "{{ f({{ {0} }}) }}"] {
            assert_eq!(OuterForm::of(template).precedence(), Precedence::Braced);
        }
    }

    #[test]
    fn a_template_that_only_starts_or_ends_with_a_block_is_an_atom() {
        for template in ["{{ {0} }}.f()", "S{{ x: {0} }}", "{{ {0} }}{{ {1} }}"] {
            assert_eq!(OuterForm::of(template).precedence(), Precedence::Atom);
        }
    }
}
