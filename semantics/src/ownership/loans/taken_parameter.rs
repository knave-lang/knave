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
    rules: &'t LoanRules<'t>,
}

impl<'t> TakenParameter<'t> {
    pub fn of_call(site: &'t CallSite<'t>, position: usize, rules: &'t LoanRules<'t>) -> Self {
        Self {
            ty: site.parameter(position),
            declared: Some(DeclaredParameter {
                site,
                position,
                rules,
            }),
        }
    }

    pub fn ty(&self) -> Option<&'t Type> {
        self.ty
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
}
