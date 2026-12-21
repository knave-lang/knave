use super::{Host, Lent};
use crate::syntax::Diagnostic;

pub struct BuiltinHost<'h, H> {
    host: &'h mut H,
    builtin: &'static str,
}

impl<'h, H: Host> BuiltinHost<'h, H> {
    pub fn new(host: &'h mut H, builtin: &'static str) -> Self {
        Self { host, builtin }
    }

    pub fn granted<G: ?Sized + Lent<H>, T>(
        self,
        use_group: impl FnOnce(&mut G::Facet<'_>) -> T,
    ) -> Result<T, Diagnostic> {
        self.host
            .lend::<G, T>(use_group)
            .ok_or_else(|| Diagnostic(format!("the host offers no group for `{}`", self.builtin)))
    }
}
