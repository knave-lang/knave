#[derive(Debug, PartialEq, Eq)]
pub enum TemplateError {
    MissingArgument(usize),
    MissingTypeArgument(String),
    UnresolvedBinder(String),
}
