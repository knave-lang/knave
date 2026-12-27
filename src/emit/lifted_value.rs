use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::{Code, Fragment};
use super::lifted_statement_writer::LiftedStatementWriter;
use super::lifted_temporary::LiftedTemporary;
use super::preceded_code::PrecededCode;

pub struct LiftedValue<'v, T: EmittedValue> {
    temporaries: Vec<LiftedTemporary>,
    value: Cow<'v, T>,
}

impl<'v, T: EmittedValue> LiftedValue<'v, T> {
    pub fn new(temporaries: Vec<LiftedTemporary>, value: Cow<'v, T>) -> Self {
        Self { temporaries, value }
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn statements(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        self.temporaries
            .iter()
            .flat_map(|temporary| temporary.statement(emitter))
            .collect()
    }

    pub fn leading_lines(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        if self.lifts_nothing() {
            return Vec::new();
        }
        let mut lines = vec![Fragment::Newline];
        lines.extend(self.statements(emitter));
        lines
    }

    pub fn precede(&self, statements: Vec<Fragment>, code: Code) -> PrecededCode {
        let preceded = PrecededCode::new(statements, code);
        if self.value.precedes_other_statements() && self.declares_locals() {
            PrecededCode::plain(preceded.into_body())
        } else {
            preceded
        }
    }

    fn declares_locals(&self) -> bool {
        (self.temporaries.iter()).any(|temporary| temporary.local().is_some())
    }

    pub fn lifts_nothing(&self) -> bool {
        self.temporaries.is_empty()
    }

    pub fn into_parts(self) -> (Vec<LiftedTemporary>, T) {
        (self.temporaries, self.value.into_owned())
    }

    #[cfg(test)]
    pub fn temporaries(&self) -> &[LiftedTemporary] {
        &self.temporaries
    }
}
