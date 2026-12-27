use std::borrow::Cow;

use super::emitted_value::EmittedValue;
use super::fragment::Fragment;
use super::lifted_statement_writer::LiftedStatementWriter;
use super::lifted_temporary::LiftedTemporary;

pub struct LiftedValue<'v, T: EmittedValue> {
    temporaries: Vec<LiftedTemporary>,
    value: Cow<'v, T>,
}

impl<'v, T: EmittedValue> LiftedValue<'v, T> {
    pub fn new(temporaries: Vec<LiftedTemporary>, value: Cow<'v, T>) -> Self {
        Self { temporaries, value }
    }

    pub fn statements(&self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        self.temporaries
            .iter()
            .flat_map(|temporary| temporary.statement(emitter))
            .collect()
    }

    pub fn lifts_nothing(&self) -> bool {
        self.temporaries.is_empty()
    }

    pub fn into_value(self) -> Cow<'v, T> {
        self.value
    }

    pub fn into_parts(self) -> (Vec<LiftedTemporary>, T) {
        (self.temporaries, self.value.into_owned())
    }

    #[cfg(test)]
    pub fn value(&self) -> &T {
        &self.value
    }

    #[cfg(test)]
    pub fn temporaries(&self) -> &[LiftedTemporary] {
        &self.temporaries
    }
}
