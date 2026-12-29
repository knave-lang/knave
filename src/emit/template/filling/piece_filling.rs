use super::slot::Slot;
use crate::core::{Access, Conversion, Piece};
use crate::emit::converted_argument::ConvertedArgument;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::template_error::TemplateError;
use crate::emit::type_arguments::TypeArguments;

pub(super) struct PieceFilling<'t> {
    arguments: &'t [Code],
    types: &'t TypeArguments<'t>,
}

impl<'t> PieceFilling<'t> {
    const INTO_ITERATOR: &'static str = ".into_iter()";

    pub(super) fn new(arguments: &'t [Code], types: &'t TypeArguments<'t>) -> Self {
        Self { arguments, types }
    }

    pub(super) fn code(&self, piece: &Piece, slot: &Slot<'_>) -> Result<Code, TemplateError> {
        match piece {
            Piece::Literal(literal) => Ok(Code::atom(literal.clone())),
            Piece::Placeholder {
                index,
                access,
                conversion,
            } => {
                let argument = &self.arguments[*index];
                let mut code = slot.argument(Self::converted(argument, *conversion));
                code.fragments
                    .extend(Self::conversion_to_owned(*access, argument));
                Ok(code)
            }
            Piece::TypePlaceholder { name } => {
                Self::known_type(self.types.rust_type(name), piece).map(|code| slot.type_code(code))
            }
            Piece::TypeNamePlaceholder { name } => {
                Self::known_type(self.types.shown_name(name), piece)
                    .map(|code| slot.type_code(code))
            }
            Piece::BinderPlaceholder { .. } => Err(TemplateError::UnresolvedBinder(piece.clone())),
            Piece::FormatPlaceholder { .. } => Err(TemplateError::MissingArgument(piece.clone())),
        }
    }

    fn converted(argument: &Code, conversion: Option<Conversion>) -> Code {
        match conversion {
            Some(conversion) => ConvertedArgument::new(conversion).code(argument),
            None => argument.clone(),
        }
    }

    fn conversion_to_owned(access: Access, argument: &Code) -> Option<Fragment> {
        (access == Access::Owned && argument.is_plain_name())
            .then(|| Fragment::Text(Self::INTO_ITERATOR.to_string()))
    }

    pub(super) fn known_type(
        code: Option<Code>,
        placeholder: &Piece,
    ) -> Result<Code, TemplateError> {
        code.ok_or_else(|| TemplateError::MissingTypeArgument(placeholder.clone()))
    }
}
