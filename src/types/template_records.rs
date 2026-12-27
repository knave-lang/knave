use super::template_clauses::TemplateClauses;
use super::templates::TemplateBorrows;

pub struct TemplateRecords {
    pub borrows: TemplateBorrows,
    pub clauses: TemplateClauses,
}
