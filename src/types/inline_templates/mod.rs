mod carried_schemes;
mod inline_scheme;
#[allow(clippy::module_inception)]
mod inline_templates;
mod registered_template;

pub(super) use inline_templates::InlineTemplates;
pub(super) use registered_template::RegisteredTemplate;
