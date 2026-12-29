use super::super::{RustClause, RustTemplate, TypeExpr};

pub(super) struct TemplateParts<'t> {
    template: &'t RustTemplate,
}

impl<'t> TemplateParts<'t> {
    pub(super) fn of(template: &'t RustTemplate) -> Self {
        Self { template }
    }

    pub(super) fn printed(&self, mut print_type: impl FnMut(&TypeExpr) -> String) -> Vec<String> {
        let mut parts = vec![
            format!("{:?}", self.template.template),
            print_type(&self.template.type_expr),
        ];
        if let Some(lent) = &self.template.lent {
            let lent = Self::clause(lent, &mut print_type);
            parts.push(format!("({} {lent})", RustTemplate::LENT_CLAUSE));
        }
        for clause in &self.template.clauses {
            parts.push(format!("({})", Self::clause(clause, &mut print_type)));
        }
        parts
    }

    fn clause(clause: &RustClause, print_type: &mut impl FnMut(&TypeExpr) -> String) -> String {
        format!("{} {:?}", print_type(&clause.target), clause.template)
    }
}
