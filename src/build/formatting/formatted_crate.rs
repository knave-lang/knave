use crate::emit::EmittedCrate;

pub struct FormattedCrate {
    pub emitted: EmittedCrate,
    pub scanned_tokens: usize,
}
