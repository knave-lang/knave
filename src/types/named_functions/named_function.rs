use crate::core::BindingId;
use crate::types::impls::ImplSelection;
use crate::types::ty::Type;

#[derive(Clone, Copy, Debug)]
pub struct NamedFunction<'e> {
    pub binding: BindingId,
    pub selected: Option<ImplSelection>,
    pub ty: &'e Type,
}

#[cfg(test)]
mod tests {
    use crate::types::impls::ImplSelection;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    #[test]
    fn a_wrapped_method_keeps_the_impl_that_the_method_selects() {
        let typed = TypedProgramFixture::new(
            "(use kernel trait)
             (trait weighed (weight (fn (self) int)))
             (impl weighed int (weight (n) n))
             (type weigh-each (fn ((fn ((ref int)) int)) int))
             (defn weigh-each (weigh) (weigh 1))
             (defn main ()
               (local total (weigh-each weight))
               (println total))",
        );
        let call = typed.last_let_value("main").children();
        let wrapper = call.last().expect("the call passes the method");
        assert!(wrapper.lambda_value().is_some());
        let wrapped = wrapper
            .function_value()
            .expect("the wrapper names the method");
        assert!(matches!(wrapped.selected, Some(ImplSelection::Written(_))));
    }

    #[test]
    fn a_called_method_names_itself_with_the_impl_that_it_selects() {
        let typed = TypedProgramFixture::new(
            "(use kernel trait)
             (trait weighed (weight (fn (self) int)))
             (impl weighed int (weight (n) n))
             (defn main () (local total (weight 1)) (println total))",
        );
        let call = typed.last_let_value("main").children();
        let method = call.first().expect("the call names the method");
        let named = method.function_value().expect("the method is a function");
        assert!(matches!(named.selected, Some(ImplSelection::Written(_))));
    }

    #[test]
    fn a_literal_names_no_function() {
        let typed = TypedProgramFixture::new("(defn main () (local one 1) (println one))");
        assert!(typed.last_let_value("main").function_value().is_none());
    }
}
