use super::loan_annotation::LoanAnnotation;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::template::PrecededCode;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct PlacedArguments {
    statements: Vec<Fragment>,
    codes: Vec<Code>,
}

impl PlacedArguments {
    pub fn keep_in_the_call(&mut self, code: Code) {
        self.codes.push(code);
    }

    pub fn bind(&mut self, argument: &TypedExpr, name: String, value: PrecededCode) {
        let annotation = LoanAnnotation::of(argument);
        self.statements.push(Fragment::Newline);
        self.statements
            .extend(value.bind(&format!("{name}{annotation}")));
        self.codes.push(Code::atom(name));
    }

    pub fn block(self, call: impl FnOnce(Vec<Code>) -> Code) -> Code {
        let mut statements = self.statements;
        statements.push(Fragment::Newline);
        statements.extend(call(self.codes).fragments);
        Code::block(Fragment::braced(statements))
    }
}
