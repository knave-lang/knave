use crate::core::{BinderOrigin, BindingArena, BindingId};
use crate::reader::Form;
use crate::scope::IntroductionScopes;

pub(super) struct BinderIntroductions<'t> {
    introductions: IntroductionScopes<'t>,
    bindings: &'t mut BindingArena,
}

impl<'t> BinderIntroductions<'t> {
    pub(super) fn new(
        introductions: IntroductionScopes<'t>,
        bindings: &'t mut BindingArena,
    ) -> Self {
        Self {
            introductions,
            bindings,
        }
    }

    pub(super) fn note(&mut self, binding: BindingId, name: &Form) {
        if self.introductions.carried_by_binder(name) {
            self.bindings.set_origin(binding, BinderOrigin::Introduced);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{BinderOrigin, BindingKind};
    use crate::expand::expanded_module::ExpandedModule;

    struct LocalOriginFixture;

    impl LocalOriginFixture {
        fn origin_of(local: &str, text: &str) -> BinderOrigin {
            let program = ExpandedModule::on_saved_prelude(text);
            let bindings = &program.bindings;
            let binding = bindings
                .ids()
                .filter(|binding| !bindings.is_saved(*binding))
                .filter(|binding| bindings.get(*binding).kind() == BindingKind::Local)
                .find(|binding| bindings.get(*binding).name() == local)
                .expect("the program binds the local");
            bindings.origins().of(binding)
        }
    }

    #[test]
    fn a_local_that_the_program_names_is_written() {
        let origin = LocalOriginFixture::origin_of(
            "spare",
            "(defrule with-named ((name body) (let (name 0) body)))\n(defn area (width) (with-named spare width))",
        );
        assert_eq!(origin, BinderOrigin::Written);
    }

    #[test]
    fn a_local_of_a_macro_template_is_introduced() {
        let origin = LocalOriginFixture::origin_of(
            "scratch",
            "(defrule with-scratch ((body) (let (scratch 0) body)))\n(defn area (width) (with-scratch width))",
        );
        assert_eq!(origin, BinderOrigin::Introduced);
    }

    #[test]
    fn a_parameter_of_a_macro_template_is_introduced() {
        let origin = LocalOriginFixture::origin_of(
            "ignored",
            "(defrule constantly ((value) (fn (ignored) value)))\n(defn seven () (constantly 7))",
        );
        assert_eq!(origin, BinderOrigin::Introduced);
    }

    #[test]
    fn a_pattern_name_of_a_macro_template_is_introduced() {
        let origin = LocalOriginFixture::origin_of(
            "other",
            "(defrule zeroed ((value) (match value (other 0))))\n(defn area (width) (zeroed width))",
        );
        assert_eq!(origin, BinderOrigin::Introduced);
    }
}
