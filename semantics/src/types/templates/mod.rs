mod clauses;
mod closure_carriage;
mod indexes;
mod inline_templates;
mod registered_template;
mod rust_leaf;
mod synthetic_signature;
mod synthetic_template;
mod template_author;
#[allow(clippy::module_inception)]
mod templates;
mod ties;

pub use clauses::ClauseChoice;
pub(super) use clauses::{ClauseCheck, ClauseTarget, LentCheck, TemplateClauses};
pub(super) use indexes::IndexChecks;
use inline_templates::InlineScheme;
pub(super) use inline_templates::InlineTemplates;
use registered_template::RegisteredTemplate;
pub use rust_leaf::{RustLeaf, TemplateLeaf};
pub(super) use synthetic_signature::SyntheticSignature;
pub use synthetic_template::{SyntheticTemplate, TemplateRead};
pub(super) use template_author::TemplateAuthor;
pub(super) use templates::TemplateRecords;
pub use templates::{TemplateBorrows, TemplateName};
pub use ties::{PositionTie, TemplateTies};
