use crate::emit::fragment::{Code, Fragment};
use crate::emit::preceded_code::PrecededCode;
use crate::emit::template_error::TemplateError;

pub(super) struct ArgumentTemporaries {
    statements: Vec<Fragment>,
    names: Vec<Code>,
}

impl ArgumentTemporaries {
    const PREFIX: &str = "template_argument_";

    pub(super) fn binding(arguments: Vec<PrecededCode>) -> Self {
        let mut statements = Vec::new();
        let mut names = Vec::new();
        for (index, argument) in arguments.into_iter().enumerate() {
            let name = format!("{}{index}", Self::PREFIX);
            statements.push(Fragment::Newline);
            statements.extend(argument.bind(&name));
            names.push(Code::atom(name));
        }
        Self { statements, names }
    }

    pub(super) fn block_around(
        self,
        body: impl FnOnce(&[Code]) -> Result<Code, TemplateError>,
    ) -> Result<Code, TemplateError> {
        let mut statements = self.statements;
        statements.push(Fragment::Newline);
        statements.extend(body(&self.names)?.fragments);
        Ok(Code::block(Fragment::braced(statements)))
    }
}
