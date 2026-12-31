use super::fragment::{Code, Fragment, Precedence};
use super::template::TemplateArguments;
use crate::core::{OperatorShape, ParsedTemplate, PrimitiveType, RustTemplate};
use crate::types::{
    ClauseChoice, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, WrittenBorrows,
};

pub struct DoubleNegation<'a> {
    template: &'a RustTemplate,
    arguments: &'a [TypedArgument],
}

impl<'a> DoubleNegation<'a> {
    const NEGATION: char = '!';
    const DEREFERENCE: char = '*';

    pub fn new(template: &'a RustTemplate, arguments: &'a [TypedArgument]) -> Self {
        Self {
            template,
            arguments,
        }
    }

    pub fn cancelled(&self, codes: &TemplateArguments) -> Option<Code> {
        let [argument] = self.arguments else {
            return None;
        };
        let negates_a_bool = argument.value.ty == Type::Primitive(PrimitiveType::Bool)
            && ParsedTemplate::parse(&self.template.template)
                .is_ok_and(|parsed| Self::negates(&parsed));
        let negated = codes
            .written(0)
            .filter(|code| code.precedence == Precedence::Prefix)?;
        let fragments = Self::without_negation(&negated.fragments)?;
        negates_a_bool.then_some(Code {
            precedence: Self::precedence_of(&fragments),
            fragments,
            bare_struct_literal: negated.bare_struct_literal,
        })
    }

    fn precedence_of(operand: &[Fragment]) -> Precedence {
        if Code::text_of(operand).starts_with(Self::DEREFERENCE) {
            Precedence::Prefix
        } else {
            Precedence::Atom
        }
    }

    pub fn operand_left_by<'e>(
        value: &'e TypedExpr,
        clauses: &ClauseChoice<'_>,
    ) -> Option<&'e TypedExpr> {
        let negated = Self::written_alone(Self::negated_by(value, clauses)?, clauses);
        let operand = Self::negated_by(negated, clauses)?;
        Some(Self::written_alone(operand, clauses))
    }

    fn negated_by<'e>(value: &'e TypedExpr, clauses: &ClauseChoice<'_>) -> Option<&'e TypedExpr> {
        let PassedCall { callee, arguments } = PassedCall::of(value)?;
        let [argument] = arguments else {
            return None;
        };
        (clauses.read_selected_template(callee, false, Self::negates)).then_some(&argument.value)
    }

    fn written_alone<'e>(value: &'e TypedExpr, clauses: &ClauseChoice<'_>) -> &'e TypedExpr {
        let value = WrittenBorrows::without_dereferenced(value);
        let TypedExprKind::Call(callee, arguments) = &value.kind else {
            return value;
        };
        (clauses.read_selected_template(callee, None, Self::sole_placeholder))
            .and_then(|position| arguments.get(position))
            .map_or(value, |argument| {
                Self::written_alone(&argument.value, clauses)
            })
    }

    fn sole_placeholder(template: &ParsedTemplate) -> Option<usize> {
        let operation = template.operation();
        operation.expression().ok()?.placeholder()
    }

    fn negates(template: &ParsedTemplate) -> bool {
        template.operation().shape() == Some(OperatorShape::LogicalNot)
    }

    fn without_negation(fragments: &[Fragment]) -> Option<Vec<Fragment>> {
        let (first, rest) = fragments.split_first()?;
        let stripped = match first {
            Fragment::Text(text) => {
                let inner = text.strip_prefix(Self::NEGATION)?;
                if inner.starts_with(Self::NEGATION) {
                    return None;
                }
                Fragment::Text(inner.to_string())
            }
            Fragment::Spanned(span, inner) => {
                Fragment::Spanned(*span, Self::without_negation(inner)?)
            }
            Fragment::Newline | Fragment::Grouped(..) => return None,
        };
        Some(
            std::iter::once(stripped)
                .chain(rest.iter().cloned())
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::DoubleNegation;
    use crate::emit::fragment::{Fragment, Precedence};
    use crate::source::{SourceId, Span};

    struct NegationFixture;

    impl NegationFixture {
        fn without_negation(fragments: Vec<Fragment>) -> Option<String> {
            let stripped = DoubleNegation::without_negation(&fragments)?;
            Some(stripped.iter().map(Self::text).collect())
        }

        fn text(fragment: &Fragment) -> String {
            match fragment {
                Fragment::Text(text) => text.clone(),
                Fragment::Spanned(_, inner) => inner.iter().map(Self::text).collect(),
                Fragment::Newline | Fragment::Grouped(..) => String::new(),
            }
        }
    }

    #[test]
    fn drops_one_negation_from_the_first_text() {
        let fragments = vec![Fragment::Text("!f(".into()), Fragment::Text("x)".into())];
        assert_eq!(
            NegationFixture::without_negation(fragments),
            Some("f(x)".into())
        );
    }

    #[test]
    fn drops_a_negation_inside_a_spanned_fragment() {
        let fragments = vec![Fragment::Spanned(
            Span::new(SourceId::new(0), 0..2),
            vec![Fragment::Text("!x".into())],
        )];
        assert_eq!(
            NegationFixture::without_negation(fragments),
            Some("x".into())
        );
    }

    #[test]
    fn an_operand_that_is_a_dereference_is_a_prefix() {
        for (operand, precedence) in [
            ("*looked(r)", Precedence::Prefix),
            ("(a > b)", Precedence::Atom),
            ("lit", Precedence::Atom),
        ] {
            let fragments = [Fragment::Text(operand.into())];
            assert_eq!(DoubleNegation::precedence_of(&fragments), precedence);
        }
    }

    #[test]
    fn keeps_a_double_negation_and_a_text_that_starts_on_a_new_line() {
        assert_eq!(
            NegationFixture::without_negation(vec![Fragment::Text("!!x".into())]),
            None
        );
        assert_eq!(
            NegationFixture::without_negation(vec![Fragment::Newline]),
            None
        );
        assert_eq!(
            NegationFixture::without_negation(vec![Fragment::Text("x".into())]),
            None
        );
    }
}
