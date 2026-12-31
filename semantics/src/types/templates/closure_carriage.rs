use crate::core::ClosureKind;
use crate::types::traits::TraitTable;
use crate::types::ty::{GenericId, Scheme, Type};

pub struct ClosureCarriage<'a> {
    traits: &'a TraitTable,
}

impl<'a> ClosureCarriage<'a> {
    pub fn new(traits: &'a TraitTable) -> Self {
        Self { traits }
    }

    pub fn carried<'s>(&self, scheme: &'s Scheme) -> Option<&'s Scheme> {
        self.can_carry(scheme).then_some(scheme)
    }

    fn can_carry(&self, scheme: &Scheme) -> bool {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return false;
        };
        Self::may_hold_function(result)
            || (parameters.iter()).any(|parameter| self.accepts(scheme, parameter))
    }

    fn accepts(&self, scheme: &Scheme, parameter: &Type) -> bool {
        match parameter {
            Type::Generic(generic) => self.admits_function(scheme, *generic),
            Type::Mut(_, changed) => Self::may_hold_function(changed),
            _ => parameter.holds_function(),
        }
    }

    fn admits_function(&self, scheme: &Scheme, generic: GenericId) -> bool {
        let function = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::unit()));
        (scheme.params.iter())
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .all(|bound| {
                let rows = self.traits.rows(bound.binding);
                rows.candidate_rows(&function).next().is_some()
            })
    }

    fn may_hold_function(ty: &Type) -> bool {
        matches!(ty, Type::Function(..) | Type::Generic(_))
            || ty.parts().into_iter().any(Self::may_hold_function)
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;
    use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

    struct CarriageFixture;

    impl CarriageFixture {
        fn carries(signature: &str, argument: &str) -> bool {
            let source = format!(
                "(use kernel rust-trait)
                 (rust-trait callable \"Send\" (fn () int))
                 (defn main ()
                   (local held (vec 1))
                   ((rust \"template {{0}}\" {signature}) {argument}))"
            );
            let program = TypedSource::expand(&source).typed();
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .any(|definition| Self::is_carried_in(&program, &definition.value))
        }

        fn is_carried_in(program: &TypedProgram, expr: &TypedExpr) -> bool {
            let carried = match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Rust(template))
                    if template.template.starts_with("template") =>
                {
                    let templates = program.templates.borrows.inline();
                    templates.carried_scheme(template).is_some()
                }
                _ => false,
            };
            carried
                || (expr.children().into_iter()).any(|child| Self::is_carried_in(program, child))
        }
    }

    #[test]
    fn a_signature_without_a_closure_or_a_type_parameter_carries_none() {
        assert!(!CarriageFixture::carries("(fn (int) unit)", "1"));
    }

    #[test]
    fn a_type_parameter_whose_bound_no_function_meets_carries_no_closure() {
        assert!(!CarriageFixture::carries(
            "(where ((a display)) (fn (a) unit))",
            "1"
        ));
    }

    #[test]
    fn a_borrowed_type_parameter_that_no_result_holds_carries_no_closure() {
        assert!(!CarriageFixture::carries(
            "(where (a) (fn ((ref a)) unit))",
            "(ref 1)"
        ));
    }

    #[test]
    fn a_type_parameter_that_admits_a_function_carries_a_closure() {
        assert!(CarriageFixture::carries("(where (a) (fn (a) unit))", "1"));
        assert!(CarriageFixture::carries(
            "(where ((a callable)) (fn (a) unit))",
            "(fn () 1)"
        ));
    }

    #[test]
    fn a_bound_of_another_type_parameter_keeps_no_closure_out() {
        assert!(CarriageFixture::carries(
            "(where (a (b display)) (fn (a b) unit))",
            "1 2"
        ));
    }

    #[test]
    fn a_result_and_a_changed_parameter_carry_a_closure() {
        assert!(CarriageFixture::carries(
            "(where ((a display)) (fn (a) a))",
            "1"
        ));
        assert!(CarriageFixture::carries(
            "(where (a) (fn ((mut (vec a))) unit))",
            "held"
        ));
    }

    #[test]
    fn a_function_parameter_carries_a_closure() {
        assert!(CarriageFixture::carries(
            "(fn ((fn () int)) unit)",
            "(fn () 1)"
        ));
    }
}
