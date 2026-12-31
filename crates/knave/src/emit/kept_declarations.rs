use super::fragment::Fragment;
use super::kept_binder::KeptBinder;
use super::lifted_statement_writer::LiftedStatementWriter;

pub struct KeptDeclarations {
    binders: Vec<KeptBinder>,
}

impl KeptDeclarations {
    pub fn new(binders: Vec<KeptBinder>) -> Self {
        Self { binders }
    }

    pub fn leading_lines(self, writer: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        if self.binders.is_empty() {
            return Vec::new();
        }
        let mut lines = vec![Fragment::Newline];
        for binder in self.binders {
            lines.extend(binder.declared().statement(writer));
        }
        lines
    }
}
