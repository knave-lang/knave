use super::macro_home::MacroHome;
use crate::core::BindingId;
use crate::scope::Scope;
use crate::source::Span;

pub struct ExpandedCall {
    pub binding: BindingId,
    pub call_site: Span,
    pub head_writer: Option<Scope>,
    pub home: MacroHome,
}
