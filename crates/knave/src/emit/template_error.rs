use crate::core::Piece;

#[derive(Debug, PartialEq, Eq)]
pub enum TemplateError {
    MissingArgument(Piece),
    MissingTypeArgument(Piece),
    UnresolvedBinder(Piece),
}
