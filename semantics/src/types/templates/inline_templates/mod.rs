mod carried_schemes;
mod inline_scheme;
#[allow(clippy::module_inception)]
mod inline_templates;

pub(super) use inline_scheme::InlineScheme;
pub(in crate::types) use inline_templates::InlineTemplates;
