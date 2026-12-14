use crate::interpret::arguments::{Arguments, BuiltinSite};
use crate::interpret::{StepBudget, Value, WorkMeter};
use crate::reader::{Form, FormKind, Symbol};
use crate::source::{SourceId, Span};

pub struct BuiltinFixture;

impl BuiltinFixture {
    const FUNCTION: &'static str = "built-in";

    pub fn span() -> Span {
        Span::new(SourceId::new(0), 0..0)
    }

    pub fn symbol(name: &str) -> Value {
        Value::Form(Form::new(FormKind::Symbol(Symbol::new(name)), Self::span()))
    }

    pub fn arguments(values: &[Value], limit: u64) -> Arguments<'static> {
        let site = BuiltinSite {
            function: Self::FUNCTION,
            span: Self::span(),
        };
        let budget = StepBudget::full();
        budget.set_limit(limit);
        Arguments::new(
            site,
            values.to_vec(),
            Box::leak(Box::new(WorkMeter::new(budget, Self::span()))),
        )
    }
}
