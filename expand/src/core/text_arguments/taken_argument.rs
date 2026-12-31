use crate::core::{Access, ParsedTemplate, Piece, TemplateExpression};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TakenArgument {
    Kept,
    Passed,
}

impl TakenArgument {
    const CLOSINGS: [char; 2] = [')', '}'];

    pub fn of(template: &ParsedTemplate, argument: usize) -> Option<Self> {
        if !Self::is_written_once_by_value(template, argument) {
            return None;
        }
        let operation = template.operation();
        let outermost = operation.expression().ok()?.unwrapped();
        if Self::is_passed_by(outermost, argument) {
            return Some(Self::Passed);
        }
        let is_kept =
            Self::is_last_value_of(outermost, argument) && Self::only_closings_end(template);
        is_kept.then_some(Self::Kept)
    }

    fn is_written_once_by_value(template: &ParsedTemplate, argument: usize) -> bool {
        let mut written = (template.pieces().iter()).filter(
            |piece| matches!(piece, Piece::Placeholder { index, .. } if *index == argument),
        );
        let is_by_value = matches!(
            written.next(),
            Some(Piece::Placeholder {
                access: Access::Passed,
                conversion: None,
                ..
            })
        );
        is_by_value && written.next().is_none()
    }

    fn is_passed_by(outermost: &TemplateExpression, argument: usize) -> bool {
        let passed = match outermost {
            TemplateExpression::Call(callee, passed)
                if matches!(callee.unwrapped(), TemplateExpression::Path(_)) =>
            {
                passed
            }
            TemplateExpression::MethodCall(_, passed) => passed,
            _ => return false,
        };
        (passed.iter()).any(|value| value.placeholder() == Some(argument))
    }

    fn is_last_value_of(expression: &TemplateExpression, argument: usize) -> bool {
        match expression.unwrapped() {
            TemplateExpression::Placeholder(index) => *index == argument,
            TemplateExpression::Block(statements) => (statements.last())
                .is_some_and(|statement| Self::is_last_value_of(statement, argument)),
            _ => false,
        }
    }

    fn only_closings_end(template: &ParsedTemplate) -> bool {
        match template.pieces().last() {
            Some(Piece::Literal(ending)) => (ending.chars())
                .all(|character| character.is_whitespace() || Self::CLOSINGS.contains(&character)),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TakenArgument;
    use crate::core::ParsedTemplate;

    struct TakenFixture;

    impl TakenFixture {
        fn assert_each(expected: Option<TakenArgument>, texts: &[&str]) {
            for text in texts {
                let template = ParsedTemplate::parse(text).expect("a valid template");
                assert_eq!(TakenArgument::of(&template, 0), expected, "{text}");
            }
        }
    }

    #[test]
    fn a_text_that_gives_back_an_argument_keeps_it() {
        TakenFixture::assert_each(
            Some(TakenArgument::Kept),
            &[
                "{0}",
                "({0})",
                "{{ {0} }}",
                "{{ f(); {0} }}",
                "{{ f(); ({0}) }}",
                "{{ if {1} {{ f() }} {0} }}",
                "{{ {{ f(); {0} }} }}",
            ],
        );
    }

    #[test]
    fn a_text_whose_outermost_call_gets_an_argument_passes_it() {
        TakenFixture::assert_each(
            Some(TakenArgument::Passed),
            &[
                "f({0})",
                "(f({0}))",
                "f({1}, ({0}))",
                "f::<i64>({0})",
                "std::iter::once_with({0})",
                "{1}.map({0})",
                "{1}.iter().map({0})",
            ],
        );
    }

    #[test]
    fn a_text_that_binds_passes_or_gives_back_an_argument_in_another_way_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "1 + f({0})",
                "[{0}, {1}]",
                "({0}, 1)",
                "Kept {{ work: {0} }}",
                "{{ let work = {0}; work() }}",
                "{{ let mut work = {0}; work }}",
                "{{ let work: Box<dyn Fn()> = {0}; work() }}",
                "{{ f({0}) }}",
                "{{ fn f<F: Copy>(f: F) {{}} f({0}) }}",
                "f({0}).into_iter()",
                "f(Box::new({0}))",
                "{1}({0})",
                "(|work| work)({0})",
                "return {0}",
                "loop {{ break; }} {0}",
                "{{ {0}(); {0} }}",
                "{{ let work = &{0}; work(); {0} }}",
                "if {1} {{ {0} }} else {{ {2} }}",
            ],
        );
    }

    #[test]
    fn a_text_whose_own_closure_takes_an_argument_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "move || {0}()",
                "move |x| f(x, {0}(x))",
                "Box::new(move || {0}())",
                "async move {{ {0}() }}",
            ],
        );
    }

    #[test]
    fn a_text_that_only_calls_or_borrows_an_argument_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "{0}({1})",
                "({0})()",
                "&{0}",
                "&mut {0}",
                "f(&{0})",
                "f({&0})",
                "{&0}",
                "f({1})",
                "\"{0}\".len()",
                "\"{0}\"",
                "({0}(), {0}())",
                "|| {0}()",
                "vec![{0}()]",
                "{{ let value = {0}(); move || value }}",
                "for _ in 0..3 {{ {0}(); }}",
                "{{ let _ = {0}; 1 }}",
                "match {1} {{ _ => ({0})() }}",
            ],
        );
    }

    #[test]
    fn a_text_that_uses_an_argument_in_any_other_way_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "{0}.work",
                "{0}?",
                "match {0} {{ work => work() }}",
                "*{0}",
                "{{ let (work, _) = {0}; work() }}",
                "{{ {0}; 1 }}",
                "{{ {0}; }}",
                "{{ {{ {0}; }} }}",
                "[{0}; 3]",
                "vec![{0}]",
                "vec![f({0})]",
                "std::ptr::addr_of!({0}).is_null()",
                "{index 0}",
                "f({owned 0})",
            ],
        );
    }

    #[test]
    fn a_text_that_only_clones_an_argument_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "{0}.clone()",
                "({0}).clone()()",
                "move || {0}.clone()",
                "{{ {0}(); {0}.clone() }}",
            ],
        );
    }

    #[test]
    fn a_text_that_takes_an_argument_beside_another_use_or_in_a_body_that_repeats_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "({0}, {0})",
                "f({0}, {0})",
                "f({0}, vec![{0}])",
                "({0}.clone(), {0})",
                "(move || {0}(), move || {0}())",
                "|| {0}",
                "|| f({0})",
                "move || {0}",
                "for _ in 0..2 {{ f({0}); }}",
            ],
        );
    }

    #[test]
    fn a_text_that_calls_an_argument_at_once_or_in_a_body_is_not_listed() {
        TakenFixture::assert_each(
            None,
            &[
                "{0}()",
                "{{ let work = {0}; for _ in 0..2 {{ work(); }} }}",
                "move || ({0}(), {0}())",
                "|| {0}()",
                "for _ in 0..2 {{ {0}(); }}",
                "vec![{0}()]",
            ],
        );
    }
}
