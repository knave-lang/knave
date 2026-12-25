#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fixity {
    Evident,
    FallbackLiteral,
    Derived,
    OpenCall,
    Literal,
    Unfixed,
}
