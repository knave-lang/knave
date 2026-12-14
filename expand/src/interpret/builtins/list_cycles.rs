use super::builtin_fixture::BuiltinFixture;
use super::lists::ListOperations;
use crate::diagnostic::Diagnostic;
use crate::interpret::{StepBudget, Value};

struct CycleFixture;

impl CycleFixture {
    fn list(values: Vec<Value>) -> Value {
        Self::called(values, |lists| lists.list())
    }

    fn concat(values: Vec<Value>) -> Value {
        Self::called(values, |lists| lists.concat())
    }

    fn called(
        values: Vec<Value>,
        run: impl for<'a> Fn(&ListOperations<'a>) -> Result<Value, Diagnostic>,
    ) -> Value {
        let arguments = BuiltinFixture::arguments(&values, StepBudget::DEFAULT_LIMIT);
        run(&ListOperations::new(&arguments, BuiltinFixture::span()))
            .unwrap_or_else(|problem| panic!("the call evaluates: {}", problem.title()))
    }

    fn printed(value: &Value) -> String {
        value
            .to_form()
            .expect("within the form limit")
            .expect("a list is code")
            .to_string()
    }
}

#[test]
fn concat_of_a_list_with_itself_nested_frees_the_list_once_its_values_drop() {
    let built = CycleFixture::list(vec![
        BuiltinFixture::symbol("a"),
        BuiltinFixture::symbol("b"),
    ]);
    let watched = built
        .as_code_list()
        .and_then(|list| list.watched_buffer())
        .expect("a built list has a buffer");
    let nested = CycleFixture::list(vec![built.clone()]);
    let joined = CycleFixture::concat(vec![built, nested]);
    assert_eq!(CycleFixture::printed(&joined), "(a b (a b))");
    drop(joined);
    assert!(watched.upgrade().is_none());
}
