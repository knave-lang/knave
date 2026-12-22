use super::fragment::Code;
use super::template_error::TemplateError;
use crate::core::Piece;
use crate::types::Type;

#[derive(Clone, Default)]
pub struct TypeArguments {
    arguments: Vec<TypeArgument>,
}

#[derive(Clone)]
struct TypeArgument {
    parameter: String,
    ty: Type,
    rust: Code,
    shown: Option<Code>,
}

impl TypeArguments {
    pub fn new(bindings: Vec<(String, Type)>, spelling: impl Fn(&Type) -> String) -> Self {
        let arguments = bindings
            .into_iter()
            .map(|(parameter, ty)| TypeArgument {
                parameter,
                rust: Code::atom(spelling(&ty)),
                ty,
                shown: None,
            })
            .collect();
        Self { arguments }
    }

    pub fn code(&self, piece: &Piece) -> Result<Code, TemplateError> {
        match piece {
            Piece::Literal(text) => Ok(Code::atom(text.clone())),
            Piece::TypePlaceholder { name } => self
                .found(name, |argument| Some(&argument.rust))
                .ok_or_else(|| TemplateError::MissingTypeArgument(piece.clone())),
            Piece::TypeNamePlaceholder { name } => self
                .found(name, |argument| argument.shown.as_ref())
                .ok_or_else(|| TemplateError::MissingTypeArgument(piece.clone())),
            Piece::BinderPlaceholder { .. } => Err(TemplateError::UnresolvedBinder(piece.clone())),
            Piece::Placeholder { .. } | Piece::FormatPlaceholder { .. } => {
                Err(TemplateError::MissingArgument(piece.clone()))
            }
        }
    }

    fn found(
        &self,
        parameter: &str,
        code: impl Fn(&TypeArgument) -> Option<&Code>,
    ) -> Option<Code> {
        self.arguments
            .iter()
            .find(|argument| argument.parameter == parameter)
            .and_then(code)
            .cloned()
    }

    pub fn with_shown(mut self, parameter: &str, name: impl Fn(&Type, &Code) -> Code) -> Self {
        for argument in &mut self.arguments {
            if argument.parameter == parameter {
                argument.shown = Some(name(&argument.ty, &argument.rust));
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::TypeArguments;
    use crate::core::{Access, Piece, PrimitiveType};
    use crate::emit::fragment::Code;
    use crate::emit::template_error::TemplateError;
    use crate::types::Type;

    struct ArgumentsFixture;

    impl ArgumentsFixture {
        fn target() -> TypeArguments {
            let target = Type::Primitive(PrimitiveType::I64);
            TypeArguments::new(vec![("target".to_string(), target)], |_| "i64".to_string())
        }

        fn filled(piece: &Piece) -> Result<String, TemplateError> {
            Self::target()
                .with_shown("target", |_, _| Code::atom("\"int\""))
                .code(piece)
                .map(|code| code.text())
        }

        fn type_name(name: &str) -> Piece {
            Piece::TypeNamePlaceholder {
                name: name.to_string(),
            }
        }
    }

    #[test]
    fn fills_a_type_and_its_shown_name() {
        let rust = Piece::TypePlaceholder {
            name: "target".to_string(),
        };
        let shown = ArgumentsFixture::type_name("target");
        assert_eq!(ArgumentsFixture::filled(&rust), Ok("i64".to_string()));
        assert_eq!(ArgumentsFixture::filled(&shown), Ok("\"int\"".to_string()));
    }

    #[test]
    fn keeps_a_literal() {
        let literal = Piece::Literal("::<".to_string());
        assert_eq!(ArgumentsFixture::filled(&literal), Ok("::<".to_string()));
    }

    #[test]
    fn a_name_needs_its_parameter_and_a_shown_name() {
        let missing = |piece: &Piece| Err(TemplateError::MissingTypeArgument(piece.clone()));
        let other = ArgumentsFixture::type_name("other");
        let target = ArgumentsFixture::type_name("target");
        let unshown = ArgumentsFixture::target()
            .code(&target)
            .map(|code| code.text());
        assert_eq!(ArgumentsFixture::filled(&other), missing(&other));
        assert_eq!(unshown, missing(&target));
    }

    #[test]
    fn fills_no_binder_argument_or_format() {
        let binder = Piece::BinderPlaceholder {
            name: "left".to_string(),
        };
        let argument = Piece::Placeholder {
            index: 1,
            access: Access::Passed,
            conversion: None,
        };
        let format = Piece::FormatPlaceholder { index: 2 };
        assert_eq!(
            ArgumentsFixture::filled(&binder),
            Err(TemplateError::UnresolvedBinder(binder.clone()))
        );
        assert_eq!(
            ArgumentsFixture::filled(&argument),
            Err(TemplateError::MissingArgument(argument.clone()))
        );
        assert_eq!(
            ArgumentsFixture::filled(&format),
            Err(TemplateError::MissingArgument(format.clone()))
        );
    }
}
