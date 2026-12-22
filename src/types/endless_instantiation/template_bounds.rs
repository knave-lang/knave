use crate::core::{BindingId, RustTemplate, TypeBinder, TypeExpr, TypeExprKind};
use crate::types::ty::Type;

pub(super) struct TemplateBounds<'t> {
    binders: &'t [TypeBinder],
    parameters: &'t [TypeExpr],
}

pub(super) struct MetBound {
    pub(super) trait_binding: BindingId,
    pub(super) implementor: Type,
    pub(super) position: usize,
}

impl<'t> TemplateBounds<'t> {
    pub(super) fn of(template: &'t RustTemplate) -> Option<Self> {
        let TypeExprKind::Where(binders, body) = template.type_expr.kind() else {
            return None;
        };
        let TypeExprKind::Function(_, parameters, _) = body.kind() else {
            return None;
        };
        Some(Self {
            binders,
            parameters,
        })
    }

    pub(super) fn traits(&self) -> impl Iterator<Item = BindingId> {
        let bounds = self.binders.iter().flat_map(|binder| &binder.bounds);
        bounds.map(|bound| bound.binding)
    }

    pub(super) fn takes_a_variable_at(&self, position: usize) -> bool {
        let parameter = self.parameters.get(position);
        parameter.is_some_and(|parameter| {
            let mut binders = self.binders.iter();
            binders.any(|binder| Self::names(parameter, binder.variable))
        })
    }

    pub(super) fn met_by(&self, passed: &[Type]) -> Vec<MetBound> {
        let binders = self.binders.iter();
        binders
            .flat_map(|binder| self.met_for(binder, passed))
            .collect()
    }

    fn met_for(&self, binder: &TypeBinder, passed: &[Type]) -> Vec<MetBound> {
        let mut parameters = self.parameters.iter().zip(passed).enumerate();
        let filled = parameters.find_map(|(position, (written, passed))| {
            Some((position, Self::filling(written, passed, binder.variable)?))
        });
        let Some((position, implementor)) = filled else {
            return Vec::new();
        };
        let bounds = binder.bounds.iter();
        bounds
            .map(|bound| MetBound {
                trait_binding: bound.binding,
                implementor: implementor.clone(),
                position,
            })
            .collect()
    }

    fn filling<'p>(written: &TypeExpr, passed: &'p Type, variable: BindingId) -> Option<&'p Type> {
        if Self::names(written, variable) {
            return Some(passed);
        }
        (written.parts().into_iter())
            .zip(passed.parts())
            .find_map(|(written, passed)| Self::filling(written, passed, variable))
    }

    fn names(written: &TypeExpr, variable: BindingId) -> bool {
        matches!(written.kind(), TypeExprKind::Named(binding, _) if *binding == variable)
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateBounds;
    use crate::types::typed::{TypedExprKind, TypedLeaf};
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct TemplateFixture;

    impl TemplateFixture {
        fn takes_a_variable_at(position: usize) -> bool {
            let typed = TypedProgramFixture::new(
                r#"(def keep
                     (rust "{0}.keep({1}, {2})"
                       (where ((a clone) b) (fn (b (ref a) int) a))))"#,
            );
            let TypedExprKind::Leaf(TypedLeaf::Rust(template)) =
                &typed.definition_value("keep").kind
            else {
                panic!("the definition holds a template");
            };
            let bounds = TemplateBounds::of(template).expect("the template declares its variables");
            bounds.takes_a_variable_at(position)
        }
    }

    #[test]
    fn only_a_parameter_that_is_a_variable_takes_a_variable() {
        let taken = [0, 1, 2, 3].map(TemplateFixture::takes_a_variable_at);
        assert_eq!(taken, [true, false, false, false]);
    }
}
