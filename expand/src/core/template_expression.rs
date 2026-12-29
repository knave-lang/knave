pub use super::expression_tree::{TemplateArm, TemplateExpression, TemplateLiteral};
use super::lexeme::Lexeme;
use super::template_parser::TemplateParser;
use super::template_tokens::Unsupported;

impl<'t> TemplateExpression<'t> {
    pub fn parse(lexemes: &[Lexeme<'t>]) -> Result<Self, Unsupported> {
        TemplateParser::parse(lexemes)
    }

    pub fn unwrapped(&self) -> &Self {
        match self {
            Self::Group(inside) => inside.unwrapped(),
            other => other,
        }
    }

    pub fn placeholder(&self) -> Option<usize> {
        match self.unwrapped() {
            Self::Placeholder(index) => Some(*index),
            _ => None,
        }
    }

    pub fn borrowed_items(&self) -> Option<&[Self]> {
        match self.unwrapped() {
            Self::Reference {
                mutable: false,
                value,
            } => match value.unwrapped() {
                Self::Array(items) => Some(items),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn any(&self, matches: &impl Fn(&Self) -> bool) -> bool {
        matches(self) || self.children().into_iter().any(|child| child.any(matches))
    }

    pub fn operator_operands(&self) -> Vec<&Self> {
        match self {
            Self::Unary(_, value) | Self::Reference { value, .. } => vec![value],
            Self::Binary(operator, left, right) if !operator.makes_a_range() => {
                vec![left, right]
            }
            Self::Assignment(_, _, value) => vec![value],
            _ => Vec::new(),
        }
    }

    pub fn children(&self) -> Vec<&Self> {
        match self {
            Self::Placeholder(_) | Self::Literal(_) | Self::Path(_) | Self::Macro(..) => Vec::new(),
            Self::Reference { value, .. }
            | Self::Unary(_, value)
            | Self::Cast(value, _)
            | Self::Field(value)
            | Self::Closure(_, value)
            | Self::Group(value)
            | Self::Let(_, value) => vec![value],
            Self::Binary(_, left, right)
            | Self::Index(left, right)
            | Self::Assignment(_, left, right) => vec![left, right],
            Self::Call(head, rest) | Self::MethodCall(head, rest) => {
                std::iter::once(head.as_ref()).chain(rest).collect()
            }
            Self::Block(items) | Self::Tuple(items) | Self::Array(items) => items.iter().collect(),
            Self::If(condition, then, otherwise) => [condition, then]
                .into_iter()
                .chain(otherwise)
                .map(AsRef::as_ref)
                .collect(),
            Self::Match(scrutinee, arms) => std::iter::once(scrutinee.as_ref())
                .chain(arms.iter().flat_map(TemplateArm::parts))
                .collect(),
        }
    }
}

impl<'t> TemplateArm<'t> {
    fn parts(&self) -> impl Iterator<Item = &TemplateExpression<'t>> {
        self.guard.iter().chain(std::iter::once(&self.body))
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateExpression;
    use crate::core::expression_operators::UnaryOperator;
    use crate::core::{ParsedTemplate, Unsupported};

    struct ExpressionFixture;

    impl ExpressionFixture {
        fn parsed(text: &str) -> Result<String, Unsupported> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            operation
                .expression()
                .map(|expression| format!("{expression:?}"))
        }

        fn shape(text: &str) -> String {
            Self::parsed(text).expect("a supported template")
        }
    }

    #[test]
    fn binds_a_product_tighter_than_a_sum() {
        assert_eq!(
            ExpressionFixture::shape("{0} + {1} * 2"),
            "Binary(Add, Placeholder(0), Binary(Multiply, Placeholder(1), Literal(Number(\"2\"))))"
        );
    }

    #[test]
    fn binds_a_cast_tighter_than_a_division_and_looser_than_a_negation() {
        let shape = ExpressionFixture::shape("-{0} as f64 / {1}");
        let negated_cast = format!(
            "{:?}",
            TemplateExpression::Cast(
                Box::new(TemplateExpression::Unary(
                    UnaryOperator::Negate,
                    Box::new(TemplateExpression::Placeholder(0)),
                )),
                Some("f64"),
            )
        );
        assert!(shape.starts_with("Binary(Divide, "), "{shape}");
        assert!(shape.contains(&negated_cast), "{shape}");
    }

    #[test]
    fn reads_a_reference_under_each_side_of_a_comparison() {
        for text in ["&{0} == &{1}", "(&{0}) == (&{1})"] {
            let shape = ExpressionFixture::shape(text);
            assert!(shape.starts_with("Binary(Equal, "), "{text}: {shape}");
            assert_eq!(shape.matches("Reference").count(), 2, "{text}: {shape}");
        }
    }

    #[test]
    fn tells_an_assignment_from_a_comparison() {
        for (text, root) in [
            ("{0} = 1", "Assignment(None, "),
            ("{0} += 1", "Assignment(Some(Add), "),
            ("{0} <<= 1", "Assignment(Some(ShiftLeft), "),
            ("{0} == 1", "Binary(Equal, "),
            ("{0} <= 1", "Binary(LessOrEqual, "),
            ("{0} != 1", "Binary(NotEqual, "),
        ] {
            assert!(ExpressionFixture::shape(text).starts_with(root), "{text}");
        }
    }

    #[test]
    fn reads_calls_methods_macros_and_closures() {
        for (text, root) in [
            ("f({0})", "Call("),
            ("{0}.len()", "MethodCall("),
            ("{0}.parse::<{target}>()", "MethodCall("),
            ("{0}.{1}()", "MethodCall("),
            ("vec![{0}]", "Macro([\"vec\"], Ok([Placeholder(0)]))"),
            ("vec![{0}; 2]", "Macro([\"vec\"], Err(Unsupported))"),
            ("std::cfg!(unix)", "Macro([\"std\", \"cfg\"], Ok([]))"),
            ("(|x: i64| x + 1)({0})", "Call(Group(Closure("),
            ("<i64 as Default>::default()", "Call(Path([\"default\"])"),
            ("{{ ({0}, _) = (7, 0); true }}", "Block(["),
            ("({0}, 1).1", "Field(Tuple("),
            ("[{0}, 1][0]", "Index(Array("),
            ("{0}..10", "Binary(Range, "),
            (
                "0..{0}.len()",
                "Binary(Range, Literal(Number(\"0\")), MethodCall(",
            ),
        ] {
            assert!(ExpressionFixture::shape(text).starts_with(root), "{text}");
        }
    }

    #[test]
    fn reads_let_if_match_and_unsafe_blocks() {
        for (text, root) in [
            (
                "{{ let x = {0}; x + 1 }}",
                "Block([Let(Some(\"x\"), Placeholder(0)), Binary(Add, ",
            ),
            (
                "{{ let _ = {0}; \"named\" }}",
                "Block([Let(Some(\"_\"), Placeholder(0)), Literal(Text)])",
            ),
            (
                "{{ let mut r = &mut {0}; *r += 1; }}",
                "Block([Let(Some(\"r\"), Reference { mutable: true",
            ),
            (
                "if {0} == {1} {{ true }} else {{ false }}",
                "If(Binary(Equal, ",
            ),
            (
                "if {0} {{ 1 }} else if {1} {{ 2 }} else {{ 3 }}",
                "If(Placeholder(0), Block([Literal(Number(\"1\"))]), Some(If(",
            ),
            (
                "if {0} {{ {1} = 1 }}",
                "If(Placeholder(0), Block([Assignment(None, ",
            ),
            (
                "match {0} {{ 0 => true, _ => false }}",
                "Match(Placeholder(0), [TemplateArm { name: None, guard: None, body: Path([\"true\"]) }, ",
            ),
            (
                "match {0} {{ -1 => 1, 'c' => 2, \"t\" => 3, ref mut r if *r > 0 => 4, _ => {{ 5 }} }}",
                "Match(Reference { mutable: true, value: Placeholder(0) }, [TemplateArm { name: None, guard: None, body: Literal(Number(\"1\")) }, ",
            ),
            (
                "match {0} {{ ref r => *r, mut r => r }}",
                "Match(Placeholder(0), [TemplateArm { name: Some(\"r\"), ",
            ),
            (
                "{{ let ref mut r = {0}; *r += 1; }}",
                "Block([Let(Some(\"r\"), Reference { mutable: true, value: Placeholder(0) }), ",
            ),
            (
                "{{ let mut r = {0}; r }}",
                "Block([Let(Some(\"r\"), Placeholder(0)), ",
            ),
            (
                "match &{0} {{ v => std::mem::size_of_val(v) }}",
                "Match(Reference { mutable: false",
            ),
            (
                "{{ match {0} {{ _ => {{}} }} {1} }}",
                "Block([Match(Placeholder(0), [TemplateArm { name: Some(\"_\"), guard: None, body: Block([]) }]), Placeholder(1)])",
            ),
            (
                "{{ let p = &raw mut {0}; unsafe {{ *p += 1 }}; true }}",
                "Block([Let(Some(\"p\"), Reference { mutable: true",
            ),
            ("&raw const {0}", "Reference { mutable: false"),
            (
                "match {0} {{ 0 => {{ 1 }} _ => 2 }}",
                "Match(Placeholder(0), [TemplateArm { name: None, guard: None, body: Block([Literal(Number(\"1\"))]) }, ",
            ),
            (
                "{{ if {0} {{}} {1} }}",
                "Block([If(Placeholder(0), Block([]), None), Placeholder(1)])",
            ),
            (
                "{{ {{ {0} }} {1} }}",
                "Block([Block([Placeholder(0)]), Placeholder(1)])",
            ),
        ] {
            let shape = ExpressionFixture::shape(text);
            assert!(shape.starts_with(root), "{text}: {shape}");
        }
    }

    #[test]
    fn ends_a_block_like_statement_before_an_operator() {
        for (text, part) in [
            ("{{ if {0} {{}} *{1} += 1 }}", "), Assignment("),
            ("{{ {{}} &{1}; {0} }}", "[Block([]), Reference {"),
            ("{{ unsafe {{}} -{1}; {0} }}", "[Block([]), Unary("),
            (
                "match {0} {{ 0 => {{}} -1 => 1 }}",
                "body: Block([]) }, TemplateArm { name: None, guard: None, body: Literal(",
            ),
            ("{{ {{ {0} }}.len() + 1 }}", "[Binary(Add, MethodCall("),
        ] {
            assert!(ExpressionFixture::shape(text).contains(part), "{text}");
        }
    }

    #[test]
    fn refuses_syntax_outside_the_subset() {
        for text in [
            "{{ for _ in 0..3 {{}} {0} }}",
            "{{ while {0} {{}} }}",
            "if let Some(x) = {0} {{ x }} else {{ 0 }}",
            "match {0} {{ Some(x) => x, None => 0 }}",
            "match {0} {{ 1 | 2 => true, _ => false }}",
            "{{ let (a, b) = {0}; a }}",
            "{{ let x: i64 = {0}; x }}",
            "if {0} {{ 1 }} else 2",
            "&raw {0}",
            "match {0} {{ -x => 1 }}",
            "match {0} {{ -\"x\" => 1 }}",
            "match {0} {{ 0 => 1 _ => 2 }}",
            "{0}?",
            "return {0}",
            "{0}.{1} + 1",
            "{1}!({0})",
            "[{0}; 2]",
            "{0} +",
            "({0}",
            "",
        ] {
            assert_eq!(ExpressionFixture::parsed(text), Err(Unsupported), "{text}");
        }
    }

    #[test]
    fn names_the_operands_an_operator_reads() {
        let template = ParsedTemplate::parse("{0} += -{1}").expect("a valid template");
        let operation = template.operation();
        let expression = operation.expression().expect("a supported template");
        assert_eq!(
            expression
                .operator_operands()
                .iter()
                .map(|operand| format!("{operand:?}"))
                .collect::<Vec<_>>(),
            ["Unary(Negate, Placeholder(1))"]
        );
    }
}
