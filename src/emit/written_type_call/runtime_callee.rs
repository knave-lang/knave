use super::runtime_signature::RuntimeSignature;
use super::written_callee::WrittenCallee;
use crate::emit::emitted_code::EmittedCode;
use crate::emit::runtime::RuntimeModule;
use crate::emit::runtime_part::RuntimePart;

pub(super) struct RuntimeCallee<'t> {
    written: WrittenCallee<'t>,
}

impl<'t> RuntimeCallee<'t> {
    const PATH_SEPARATOR: &'static str = "::";

    pub(super) fn of(callee: &'t str) -> Option<Self> {
        let named = callee.strip_prefix(EmittedCode::RUNTIME_PATH)?;
        Some(Self {
            written: WrittenCallee::of(named),
        })
    }

    pub(super) fn has_one_result_type(&self) -> bool {
        self.signature()
            .is_some_and(|signature| signature.is_result_fixed_by(&self.written.type_arguments()))
    }

    fn signature(&self) -> Option<RuntimeSignature<'static>> {
        let path = self.written.path();
        let (item, function) = path
            .split_once(Self::PATH_SEPARATOR)
            .unwrap_or((path, path));
        let source = RuntimeModule::fixed_source(RuntimePart::named(item)?)?;
        RuntimeSignature::of(function, source)
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeCallee;

    struct CalleeFixture;

    impl CalleeFixture {
        fn has_one_result_type(callee: &str) -> bool {
            RuntimeCallee::of(callee).is_some_and(|callee| callee.has_one_result_type())
        }
    }

    #[test]
    fn a_function_with_a_concrete_result_has_one_result_type() {
        for callee in ["length", "count", "is_even", "seconds", "exit", "lines"] {
            let callee = format!("crate::rt::{callee}");
            assert!(CalleeFixture::has_one_result_type(&callee), "{callee}");
        }
    }

    #[test]
    fn a_function_with_a_generic_result_does_not_have_one_result_type() {
        for callee in ["convert", "max", "min", "unwrap_ok", "expect_ok"] {
            let callee = format!("crate::rt::{callee}");
            assert!(!CalleeFixture::has_one_result_type(&callee), "{callee}");
        }
    }

    #[test]
    fn a_turbofish_that_writes_the_result_gives_one_result_type() {
        assert!(CalleeFixture::has_one_result_type(
            "crate::rt::convert::<i64, _>"
        ));
        assert!(!CalleeFixture::has_one_result_type(
            "crate::rt::convert::<_, usize>"
        ));
    }

    #[test]
    fn a_turbofish_that_writes_a_pointer_does_not_give_one_result_type() {
        for pointer in ["&Vec<{a}>", "Box<{a}>", "std::rc::Rc<{a}>"] {
            let callee = format!("crate::rt::max::<{pointer}>");
            assert!(!CalleeFixture::has_one_result_type(&callee), "{callee}");
        }
    }

    #[test]
    fn a_trait_function_is_judged_by_its_declaration() {
        assert!(CalleeFixture::has_one_result_type(
            "crate::rt::Source::slurp"
        ));
        assert!(!CalleeFixture::has_one_result_type(
            "crate::rt::Separator::split"
        ));
        assert!(!CalleeFixture::has_one_result_type(
            "crate::rt::Record::open"
        ));
    }

    #[test]
    fn a_name_that_is_not_a_runtime_function_does_not_have_one_result_type() {
        assert!(!CalleeFixture::has_one_result_type("crate::rt::Shown"));
        assert!(!CalleeFixture::has_one_result_type(
            "crate::rt::Number::from_literal"
        ));
        assert!(!CalleeFixture::has_one_result_type("crate::rt::missing"));
        assert!(!CalleeFixture::has_one_result_type("std::process::exit"));
    }
}
