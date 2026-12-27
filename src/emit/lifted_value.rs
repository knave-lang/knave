use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::Fragment;
use super::lifted_statement_writer::LiftedStatementWriter;
use super::lifted_statements::LiftedStatements;
use super::lifted_temporaries::LiftedTemporaries;
use super::lifted_temporary::LiftedTemporary;

pub struct LiftedValue<'v, T: EmittedValue> {
    temporaries: LiftedTemporaries,
    value: Cow<'v, T>,
}

impl<'v, T: EmittedValue> LiftedValue<'v, T> {
    pub fn new(temporaries: LiftedTemporaries, value: Cow<'v, T>) -> Self {
        Self { temporaries, value }
    }

    pub fn unlifted(value: &'v T) -> Self {
        Self::new(LiftedTemporaries::default(), Cow::Borrowed(value))
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn statements(&self, writer: &mut impl LiftedStatementWriter) -> LiftedStatements {
        if self.value.precedes_other_statements() {
            self.temporaries.enclosing_statements(writer)
        } else {
            LiftedStatements::new(self.temporaries.statements(writer), Vec::new())
        }
    }

    pub fn leading_lines(&self, writer: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        if self.lifts_nothing() {
            return Vec::new();
        }
        let mut lines = vec![Fragment::Newline];
        lines.extend(self.temporaries.statements(writer));
        lines
    }

    pub fn lifts_nothing(&self) -> bool {
        self.temporaries.is_empty()
    }

    pub fn into_parts(self) -> (Vec<LiftedTemporary>, T) {
        (self.temporaries.into_vec(), self.value.into_owned())
    }

    #[cfg(test)]
    pub fn temporaries(&self) -> &[LiftedTemporary] {
        self.temporaries.as_slice()
    }
}
