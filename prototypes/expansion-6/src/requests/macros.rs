use super::Request;
use crate::syntax::{Diagnostic, Form};

pub struct MacroApplication<'f>(pub &'f Form);

impl Request for MacroApplication<'_> {
    type Answer<'a> = Result<Form, Diagnostic>;
}

pub struct EvaluatedGlobal<'n>(pub &'n str);

impl Request for EvaluatedGlobal<'_> {
    type Answer<'a> = Result<Form, Diagnostic>;
}
