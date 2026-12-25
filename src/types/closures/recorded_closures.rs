use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub struct RecordedClosures<'p> {
    program: &'p TypedProgram,
}

impl<'p> RecordedClosures<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn includes(&self, closure_type: &Type) -> bool {
        matches!(
            closure_type,
            Type::Function(_, _, result) if self.program.function_type_returns_borrow(result)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::RecordedClosures;
    use crate::types::typed_program_fixture::TypedProgramFixture;
    use crate::types::{ClosureKind, Type};

    struct ClosureFixture;

    impl ClosureFixture {
        fn records_closure_returning(result: Type) -> bool {
            let typed = TypedProgramFixture::new("(defn main ())");
            let closure = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result));
            RecordedClosures::new(typed.program()).includes(&closure)
        }
    }

    #[test]
    fn only_a_closure_that_returns_a_borrow_is_recorded() {
        assert!(ClosureFixture::records_closure_returning(Type::str_ref()));
        assert!(!ClosureFixture::records_closure_returning(Type::bool()));
    }
}
