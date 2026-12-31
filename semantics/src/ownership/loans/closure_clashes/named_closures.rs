use crate::core::BindingId;
use crate::ownership::whole_value_changes::WholeValueChanges;
use crate::types::TypedLambda;

pub struct NamedClosures<'p> {
    function: &'p TypedLambda,
    closures: Vec<(BindingId, &'p TypedLambda)>,
}

impl<'p> NamedClosures<'p> {
    pub fn of(function: &'p TypedLambda) -> Self {
        Self {
            function,
            closures: (function.body.let_bindings())
                .filter_map(|(binder, value)| Some((binder.binding, value.lambda_value()?)))
                .collect(),
        }
    }

    pub fn closure(&self, name: BindingId) -> Option<&'p TypedLambda> {
        let (_, closure) = self.closures.iter().find(|(named, _)| *named == name)?;
        self.keeps_its_closure(name).then_some(closure)
    }

    pub fn names_of(
        &self,
        sought: impl Fn(&TypedLambda) -> bool,
    ) -> impl Iterator<Item = BindingId> {
        (self.closures.iter())
            .filter(move |(_, closure)| sought(closure))
            .map(|(name, _)| *name)
            .filter(|name| self.keeps_its_closure(*name))
    }

    fn keeps_its_closure(&self, name: BindingId) -> bool {
        WholeValueChanges::site(self.function, name).is_none()
    }
}
