use crate::core::{
    PrimitiveType, PromotedCalls, PromotedValue, TemplateExpression, TemplateLiteral,
};
use crate::types::{Type, TypedArgument, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct OperandTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> OperandTypes<'p> {
    const BOOLEANS: [&'static str; 2] = ["true", "false"];

    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn is_builtin(&self, ty: &Type) -> bool {
        self.primitive(ty).is_some_and(|primitive| {
            primitive.is_integer()
                || primitive.is_float()
                || matches!(primitive, PrimitiveType::Bool | PrimitiveType::Char)
        })
    }

    pub fn is_builtin_operand(
        &self,
        operand: &TemplateExpression,
        arguments: &[TypedArgument],
    ) -> bool {
        match operand.unwrapped() {
            TemplateExpression::Placeholder(index) => arguments
                .get(*index)
                .is_some_and(|argument| self.is_builtin(&argument.value.ty)),
            TemplateExpression::Literal(literal) => {
                matches!(
                    literal,
                    TemplateLiteral::Number(_) | TemplateLiteral::Character
                )
            }
            TemplateExpression::Path(segments) => Self::names_a_builtin(segments),
            TemplateExpression::Unary(..) => true,
            TemplateExpression::Binary(operator, ..) => !operator.makes_a_range(),
            TemplateExpression::Cast(_, target) => {
                target.is_some_and(|name| PrimitiveType::named_in_rust(name).is_some())
            }
            call => PromotedCalls::value(call) == Some(PromotedValue::Builtin),
        }
    }

    fn names_a_builtin(segments: &[&str]) -> bool {
        match segments {
            [single] => Self::BOOLEANS.contains(single),
            [head, _, ..] => PrimitiveType::named_in_rust(head).is_some(),
            [] => false,
        }
    }

    pub fn is_integer(&self, ty: &Type) -> bool {
        self.primitive(ty)
            .is_some_and(|primitive| primitive.is_integer())
    }

    pub fn is_float(&self, ty: &Type) -> bool {
        self.primitive(ty)
            .is_some_and(|primitive| primitive.is_float())
    }

    pub fn primitive(&self, ty: &Type) -> Option<PrimitiveType> {
        match ty {
            Type::Primitive(primitive) => Some(*primitive),
            Type::Generic(generic) => self
                .program
                .literal_generics
                .get(generic)
                .map(|literal| literal.default_type()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OperandTypes;
    use crate::core::ParsedTemplate;
    use crate::types::TypedProgramFixture;

    struct BuiltinFixture;

    impl BuiltinFixture {
        fn is_builtin(text: &str) -> bool {
            let fixture = TypedProgramFixture::new("");
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            OperandTypes::new(fixture.program()).is_builtin_operand(expression, &[])
        }
    }

    #[test]
    fn finds_a_value_of_a_builtin_type() {
        for text in [
            "1",
            "b'a'",
            "true",
            "i64::MAX",
            "std::mem::size_of::<i64>()",
            "cfg!(unix)",
            "line!()",
            "(1 + 1)",
            "((1))",
            "-1",
            "1 as i64",
        ] {
            assert!(BuiltinFixture::is_builtin(text), "{text}");
        }
    }

    #[test]
    fn finds_a_value_of_another_type() {
        for text in [
            "option_env!(\"X\")",
            "None",
            "\"a\"",
            "(1, 2)",
            "()",
            "x.line",
            "x[1]",
            "f(1)",
            "std::f64::consts::PI",
            "1 as (i64)",
            "&1",
            "(&1)",
            "Some(1)",
            "std::ptr::null::<u8>()",
            "0..1",
            "{0}",
        ] {
            assert!(!BuiltinFixture::is_builtin(text), "{text}");
        }
    }
}
