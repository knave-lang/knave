use super::call_site::CallSite;
use super::loan_rules::LoanRules;
use crate::types::{Type, TypedBinder};

pub struct TakenParameter<'t> {
    ty: Option<&'t Type>,
    declared: Option<DeclaredParameter<'t>>,
}

struct DeclaredParameter<'t> {
    site: &'t CallSite<'t>,
    position: usize,
    is_coerced: bool,
    rules: &'t LoanRules<'t>,
}

impl<'t> TakenParameter<'t> {
    pub fn of_call(site: &'t CallSite<'t>, position: usize, rules: &'t LoanRules<'t>) -> Self {
        Self {
            ty: site.parameter(position),
            declared: Some(DeclaredParameter {
                site,
                position,
                is_coerced: false,
                rules,
            }),
        }
    }

    pub fn taking_coerced(mut self, coerced: &[usize]) -> Self {
        if let Some(declared) = &mut self.declared {
            declared.is_coerced = coerced.contains(&declared.position);
        }
        self
    }

    pub fn takes_a_coerced_argument(&self) -> bool {
        (self.declared.as_ref()).is_some_and(|declared| declared.is_coerced)
    }

    pub fn ty(&self) -> Option<&'t Type> {
        self.ty
    }

    pub fn lends_a_written_mut_at_the_call(&self) -> bool {
        (self.declared.as_ref()).is_some_and(DeclaredParameter::lends_a_written_mut_at_the_call)
    }

    pub fn references_hidden(&self, passed: usize) -> usize {
        let shown = (self.ty).map_or(passed, Type::depth_of_references_and_muts);
        if passed <= shown {
            return 0;
        }
        let declared = (self.declared.as_ref()).map_or(0, DeclaredParameter::references);
        passed.saturating_sub(shown.max(declared))
    }
}

impl<'t> From<&'t TypedBinder> for TakenParameter<'t> {
    fn from(binder: &'t TypedBinder) -> Self {
        Self {
            ty: Some(&binder.ty),
            declared: None,
        }
    }
}

impl DeclaredParameter<'_> {
    fn lends_a_written_mut_at_the_call(&self) -> bool {
        (self.rules.ties()).lends_a_written_mut_at_the_call(self.site.callee(), self.position)
    }

    fn references(&self) -> usize {
        (self.rules.ties()).references_declared(self.site.callee(), self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::TakenParameter;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::call_site::CallSite;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::types::PassedCall;

    struct PassedToABoundCall;

    impl PassedToABoundCall {
        const PROGRAM: &str = r#"
(type owned-size (fn (string) int))
(defn owned-size (text) 1)
(type borrowed-size (fn ((ref string)) int))
(defn borrowed-size (text) 1)
(defn main ()
  (local owned (owned-size (str "a")))
  (local borrowed (borrowed-size (str "a")))
  (println owned borrowed))
"#;

        fn references_hidden(call: &str, position: usize, passed: usize) -> usize {
            let source = LambdaSource::new(Self::PROGRAM);
            let rules = LoanSource::rules(source.program());
            let site = PassedCall::of(source.bound(call)).map(CallSite::new);
            let site = site.expect("the value is a call");
            TakenParameter::of_call(&site, position, &rules).references_hidden(passed)
        }
    }

    #[test]
    fn a_value_parameter_hides_each_reference_of_its_argument() {
        assert_eq!(PassedToABoundCall::references_hidden("owned", 0, 2), 2);
    }

    #[test]
    fn a_reference_parameter_hides_the_references_past_its_own() {
        assert_eq!(PassedToABoundCall::references_hidden("borrowed", 0, 1), 0);
        assert_eq!(PassedToABoundCall::references_hidden("borrowed", 0, 2), 1);
    }

    #[test]
    fn a_position_without_a_parameter_hides_nothing() {
        assert_eq!(PassedToABoundCall::references_hidden("owned", 1, 2), 0);
    }

    #[test]
    fn a_binder_hides_the_references_past_its_type() {
        let source = LambdaSource::new(PassedToABoundCall::PROGRAM);
        let parameter = TakenParameter::from(source.binder("owned"));
        assert_eq!(parameter.references_hidden(1), 1);
        assert_eq!(parameter.references_hidden(0), 0);
    }

    struct WrittenMutArgument;

    impl WrittenMutArgument {
        const PROGRAM: &str = r#"
(deftrait mixer
  (mix! (fn ((mut self) (mut (vec int)) int) int))
  (seen! (fn ((mut (vec int)) self) int)))
(defstruct sack :items (vec int))
(impl mixer sack
  (mix! (self numbers added) (push! numbers added) added)
  (seen! (numbers self) (push! numbers 1) (len (:items self))))
(defn keep! (numbers added) (push! numbers added) added)
(def push-one! (rust "{0}.push({1})" (fn ((mut (vec int)) int) unit)))
(def both (rust "({0}, {1})" (where (a b) (fn (a b) (pair a b)))))
(defn main ()
  (local v (vec 1))
  (local s (->sack :items (vec 1)))
  (local function (keep! (mut v) 1))
  (local method (mix! (mut s) (mut v) 1))
  (local without-a-receiver (seen! (mut v) (->sack :items (vec 1))))
  (local mut-template (push-one! (mut v) 1))
  (local held-by-a-template (both (mut v) 1))
  (local inline-template ((rust "{0}.push({1})" (fn ((mut (vec int)) int) unit)) (mut v) 1))
  (println function method without-a-receiver (second held-by-a-template)))
"#;

        fn is_lent_at_the_call(call: &str, position: usize) -> bool {
            let source = LambdaSource::new(Self::PROGRAM);
            let rules = LoanSource::rules(source.program());
            let site = PassedCall::of(source.bound(call)).map(CallSite::new);
            let site = site.expect("the value is a call");
            TakenParameter::of_call(&site, position, &rules).lends_a_written_mut_at_the_call()
        }
    }

    #[test]
    fn a_function_lends_a_written_mut_at_the_call() {
        assert!(WrittenMutArgument::is_lent_at_the_call("function", 0));
    }

    #[test]
    fn only_the_receiver_of_a_trait_method_is_lent_at_the_call() {
        assert!(WrittenMutArgument::is_lent_at_the_call("method", 0));
        assert!(!WrittenMutArgument::is_lent_at_the_call("method", 1));
        assert!(!WrittenMutArgument::is_lent_at_the_call(
            "without-a-receiver",
            0
        ));
    }

    #[test]
    fn a_template_lends_a_written_mut_at_the_call_only_to_a_mut_parameter() {
        assert!(WrittenMutArgument::is_lent_at_the_call("mut-template", 0));
        assert!(!WrittenMutArgument::is_lent_at_the_call(
            "held-by-a-template",
            0
        ));
    }

    #[test]
    fn a_template_written_in_the_call_lends_by_the_type_it_is_called_at() {
        assert!(WrittenMutArgument::is_lent_at_the_call(
            "inline-template",
            0
        ));
        assert!(!WrittenMutArgument::is_lent_at_the_call(
            "inline-template",
            1
        ));
    }

    #[test]
    fn a_binder_takes_a_written_mut_where_it_is_written() {
        let source = LambdaSource::new(WrittenMutArgument::PROGRAM);
        let parameter = TakenParameter::from(source.binder("v"));
        assert!(!parameter.lends_a_written_mut_at_the_call());
    }
}
