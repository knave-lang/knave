#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RustName<'t> {
    first: &'t str,
    second: Option<&'t str>,
}

impl<'t> RustName<'t> {
    pub(super) fn new(first: &'t str, second: Option<&'t str>) -> Self {
        Self { first, second }
    }

    pub fn first(&self) -> &'t str {
        self.first
    }

    pub fn second(&self) -> Option<&'t str> {
        self.second
    }
}
