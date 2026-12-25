use super::expression_operators::{BinaryOperator, UnaryOperator};
use super::lexeme::Lexeme;
use super::operator_shape::OperatorShape;
use super::piece::Piece;
use super::promoted_calls::PromotedCalls;
use super::template_expression::TemplateExpression;
use super::template_lexer::TemplateLexer;
use super::template_tokens::Unsupported;

pub struct TemplateOperation<'t> {
    expression: Result<TemplateExpression<'t>, Unsupported>,
    quotes_an_argument: bool,
}

impl<'t> TemplateOperation<'t> {
    pub fn of(pieces: &'t [Piece]) -> Self {
        let mut lexer = TemplateLexer::default();
        let mut quotes_an_argument = false;
        let lexemes: Vec<Lexeme<'t>> = pieces
            .iter()
            .flat_map(|piece| match piece {
                Piece::Literal(literal) => lexer.lex(literal),
                Piece::Placeholder { index, .. } if lexer.in_code() => {
                    vec![Lexeme::Argument(*index)]
                }
                Piece::Placeholder { .. } => {
                    quotes_an_argument = true;
                    Vec::new()
                }
                Piece::TypePlaceholder { name } | Piece::BinderPlaceholder { name } => {
                    vec![Lexeme::Word(name)]
                }
                Piece::TypeNamePlaceholder { name } => Self::type_name_call(name),
                Piece::FormatPlaceholder { .. } => Vec::new(),
            })
            .collect();
        Self {
            expression: TemplateExpression::parse(&lexemes),
            quotes_an_argument,
        }
    }

    fn type_name_call(parameter: &'t str) -> Vec<Lexeme<'t>> {
        vec![
            Lexeme::Word(parameter),
            Lexeme::Symbol('('),
            Lexeme::Symbol(')'),
        ]
    }

    pub fn expression(&self) -> Result<&TemplateExpression<'t>, Unsupported> {
        self.expression.as_ref().map_err(|unsupported| *unsupported)
    }

    pub fn calls(&self) -> bool {
        self.expression
            .as_ref()
            .is_ok_and(|expression| expression.any(&PromotedCalls::is_a_call))
    }

    pub fn is_pure(&self) -> bool {
        !self.quotes_an_argument
            && self
                .expression
                .as_ref()
                .is_ok_and(|expression| !expression.any(&Self::may_write))
    }

    pub fn shape(&self) -> Option<OperatorShape> {
        self.expression.as_ref().ok().and_then(OperatorShape::of)
    }

    pub fn is_effect_free_operator(&self) -> bool {
        self.expression.as_ref().is_ok_and(|expression| {
            Self::is_operator(expression) && !expression.any(&Self::may_act)
        })
    }

    pub fn keeps_its_arguments(&self) -> bool {
        self.expression
            .as_ref()
            .is_ok_and(|expression| !expression.any(&Self::may_move))
    }

    fn is_operator(expression: &TemplateExpression) -> bool {
        matches!(
            expression.unwrapped(),
            TemplateExpression::Unary(..) | TemplateExpression::Binary(..)
        )
    }

    fn may_act(expression: &TemplateExpression) -> bool {
        PromotedCalls::is_a_call(expression)
            || matches!(expression, TemplateExpression::Assignment(..))
    }

    fn may_move(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Binary(operator, ..) => operator.makes_a_range(),
            other => !matches!(
                other,
                TemplateExpression::Placeholder(_)
                    | TemplateExpression::Literal(_)
                    | TemplateExpression::Path(_)
                    | TemplateExpression::Group(_)
                    | TemplateExpression::Reference { .. }
                    | TemplateExpression::Cast(..)
                    | TemplateExpression::Field(_)
                    | TemplateExpression::Unary(UnaryOperator::Negate | UnaryOperator::Not, _)
            ),
        }
    }

    fn may_write(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Reference { .. }
            | TemplateExpression::Block(_)
            | TemplateExpression::Match(..)
            | TemplateExpression::Closure(_)
            | TemplateExpression::Macro(_)
            | TemplateExpression::MethodCall(..)
            | TemplateExpression::Assignment(..) => true,
            TemplateExpression::Binary(operator, ..) => matches!(
                operator,
                BinaryOperator::BitAnd
                    | BinaryOperator::BitOr
                    | BinaryOperator::And
                    | BinaryOperator::Or
            ),
            TemplateExpression::Call(callee, _) => {
                !matches!(callee.unwrapped(), TemplateExpression::Path(_))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{ArithmeticOperation, ArithmeticOperator, OperatorShape, ParsedTemplate};

    struct OperationFixture;

    impl OperationFixture {
        fn parsed(text: &str) -> ParsedTemplate {
            ParsedTemplate::parse(text).expect("a valid template")
        }

        fn calls(text: &str) -> bool {
            Self::parsed(text).operation().calls()
        }

        fn is_pure(text: &str) -> bool {
            Self::parsed(text).operation().is_pure()
        }

        fn keeps_its_arguments(text: &str) -> bool {
            Self::parsed(text).operation().keeps_its_arguments()
        }

        fn is_effect_free_operator(text: &str) -> bool {
            Self::parsed(text).operation().is_effect_free_operator()
        }
    }

    #[test]
    fn finds_no_call_in_an_operator() {
        for text in [
            "{0} + {1}",
            "-{0}",
            "!{0}",
            "{&0} <= {&1}",
            "{0} + 1",
            "{0} * 2_i64",
            "{0} * 1.5",
            "{0} * 2.",
            "{0} as i64",
            "{0} as (i64)",
            "{0} as f64 / 2.0",
            "{0} == true",
            "{0} == 'a'",
            "i64::MAX - {0}",
            "true != {0}",
            "{0}..10",
            "&{0}[{1}]",
            "{0}.line != 1",
            "[true, {0} < 2, 3 > (1)]",
        ] {
            assert!(!OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_a_call_in_each_branch_and_binding() {
        for text in [
            "if {0} {{ 1 }} else {{ f({0}) }}",
            "if {0} {{ f({0}) }} else {{ 1 }}",
            "{{ let x = f({0}); x }}",
            "match {0} {{ _ => f({0}) }}",
        ] {
            assert!(OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_no_call_in_a_value_that_rust_promotes() {
        for text in [
            "({0}, 1)",
            "()",
            "Some({0})",
            "None::<i64>",
            "(\"f(\", {0})",
            "(\"a\\\"vec![\", {0})",
            "std::mem::size_of::<i64>() + {0}",
            "stringify!({0})",
            "cfg!(any(unix, windows)) == {0}",
            "(stringify!(f({0})), 1)",
            "(stringify!(vec![{0}]), 1)",
        ] {
            assert!(!OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_a_function_or_a_method_call() {
        for text in [
            "{0}.len()",
            "Box::new({0})",
            "{0}.parse::<{target}>()",
            "{0}.collect::<Vec<_>>()",
            "{0}.max(1)",
            "{name target}",
            "{0} + 1.max(2)",
            "{0} + 1 .max(2)",
            "(\"Leaf\", 1.max({0}))",
            "(stringify!(f({0})), {0}.len())",
        ] {
            assert!(OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_a_call_of_a_value() {
        for text in ["(|x: i64| x + 1)({0})", "{1}({0})", "[f][0]({0})"] {
            assert!(OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_a_macro_call() {
        for text in ["vec![{0}]", "dbg!({0}) + 1"] {
            assert!(OperationFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn names_the_shape_of_a_lone_operator() {
        for (text, shape) in [
            ("-{0}", Some(OperatorShape::Negation)),
            ("!{0}", Some(OperatorShape::LogicalNot)),
            (
                "{1} - {0}",
                Some(OperatorShape::Arithmetic(ArithmeticOperation {
                    operator: ArithmeticOperator::Subtract,
                    left_argument: 1,
                    right_argument: 0,
                })),
            ),
            ("{0} < {1}", None),
            ("{0} + {1} + 1", None),
            ("{0} + 1", None),
            ("-({0})", None),
        ] {
            assert_eq!(
                OperationFixture::parsed(text).operation().shape(),
                shape,
                "{text}"
            );
        }
    }

    #[test]
    fn finds_a_plain_expression_pure() {
        for text in [
            "{0} % 2 == 0",
            "{0} % 2 != 0",
            "{0} <= 1",
            "{0} >= 1",
            "u8::is_multiple_of({0}, 2)",
            "!u8::is_multiple_of({0}, 2)",
            "[{0}, 1][0]",
            "f::<i64>({0}).0 + str::len(\"a=\")",
            "{0} + 1 != i64::MAX",
            "{0} != 0",
            "({0}, 1).1",
            "{0} + 1 // a = b",
        ] {
            assert!(OperationFixture::is_pure(text), "{text}");
        }
    }

    #[test]
    fn finds_any_text_that_could_write_impure() {
        for text in [
            "{0} = 7",
            "({0}) += 1",
            "x <<= {0}",
            "x >>= {0}",
            "&{0}",
            "{0} && true",
            "{{ ({0}, _) = (7, 0); true }}",
            "{{ [{0}, _] = [7, 0]; true }}",
            "{{ ({0},) = (7,); true }}",
            "{{ let p = &raw mut {0}; unsafe {{ *p += 1 }}; true }}",
            "{{ *{1} += 1; match {0} {{ ref mut r => *r += 1 }}; true }}",
            "println!(\"{{}}\", {0})",
            "std::ptr::addr_of_mut!({0})",
            "(|x: i64| x + 1)({0})",
            "{0}?",
            "() == {0}.make_ascii_uppercase()",
            "[{0}.{1}()][0]",
            "{0}.{1} + 1",
            "{1}({0})",
            "{1}!({0})",
            "/* {1} */ {0} + 1",
            "\"{1}\" != \"\"",
            "{0}.max(1) as u32",
            "{0}.wrapping_mul::<i64>(2)",
            "return {0} % 2 == 0",
            "{0} | 1 == 1",
            "if {0} {{ 1 }} else {{ 2 }}",
        ] {
            assert!(!OperationFixture::is_pure(text), "{text}");
        }
    }

    #[test]
    fn finds_an_operator_without_a_call_effect_free() {
        for text in [
            "{0} + {1}",
            "-{0}",
            "!{0}",
            "{&0} == {&1}",
            "({0} + 1)",
            "{0} && {1}",
        ] {
            assert!(OperationFixture::is_effect_free_operator(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_keeps_its_arguments() {
        for text in [
            "{0} + 1",
            "-{0}",
            "!({0} == {1})",
            "&{0} == &{1}",
            "({0} as i64) < i64::MAX",
            "{0}.0 == {1}.0",
        ] {
            assert!(OperationFixture::keeps_its_arguments(text), "{text}");
        }
    }

    #[test]
    fn finds_that_an_operator_can_move_an_argument() {
        for text in [
            "*{0}",
            "({0}, 1).1 == 1",
            "[{0}][0] == {1}",
            "Some({0}) == None",
            "({0}..{1}) == ({2}..{3})",
            "!(if true {{ {0} }} else {{ {1} }} == {2})",
            "return {0} + 1",
        ] {
            assert!(!OperationFixture::keeps_its_arguments(text), "{text}");
        }
    }

    #[test]
    fn finds_no_effect_free_operator_in_a_call_an_assignment_or_a_plain_value() {
        for text in [
            "{0}.push({1})",
            "{0} + {1}.pop()",
            "-f({0})",
            "!dbg!({0})",
            "{0} = {1}",
            "{0} += 1",
            "() == ({0} = 7)",
            "{0}",
            "()",
            "return {0} + 1",
        ] {
            assert!(!OperationFixture::is_effect_free_operator(text), "{text}");
        }
    }
}
