#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Fixity {
    Evident,
    Derived,
    OpenCall,
    Literal,
    Unfixed,
}
