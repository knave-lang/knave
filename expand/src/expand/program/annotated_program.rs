use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::{BindingId, Expr, ExprKind, ItemKind, Lambda, TypeExpr};
use crate::expand::Program;

pub struct AnnotatedProgram {
    types: FxHashMap<BindingId, TypeExpr>,
}

impl AnnotatedProgram {
    pub fn with(types: impl Iterator<Item = (BindingId, TypeExpr)>) -> Self {
        Self {
            types: types.collect(),
        }
    }

    pub fn of(&self, program: &Program) -> Program {
        let mut annotated = program.clone();
        (annotated.modules.iter_mut())
            .flat_map(|module| &mut module.items)
            .for_each(|item| self.annotate(&mut item.kind));
        annotated
    }

    fn annotate(&self, item: &mut ItemKind) {
        let ItemKind::Def(_, value) = item else {
            return;
        };
        let ExprKind::Fn(lambda) = value.kind() else {
            return;
        };
        if self.writes_a_type_in(lambda) {
            let function = Expr::new(ExprKind::Fn(Rc::new(self.annotated(lambda))), value.span())
                .passed_by(value.passing_expansion());
            *value = Rc::new(function);
        }
    }

    fn writes_a_type_in(&self, lambda: &Lambda) -> bool {
        (lambda.params.iter()).any(|param| self.types.contains_key(&param.binding))
    }

    fn annotated(&self, lambda: &Lambda) -> Lambda {
        let mut annotated = lambda.clone();
        for param in &mut annotated.params {
            if let Some(written) = self.types.get(&param.binding) {
                param.annotation = Some(written.clone());
            }
        }
        annotated
    }
}

#[cfg(test)]
mod tests {
    use super::AnnotatedProgram;
    use crate::core::{BindingId, ExprKind, TypeExpr, TypeExprKind};
    use crate::expand::Program;
    use crate::expand::expanded_module::ExpandedModule;

    struct AnnotationFixture;

    impl AnnotationFixture {
        const SOURCE: &str = "(def limit 3) (defn once (f x) (f x)) (defn twice (f x) (f x))";

        fn parameters(program: &Program) -> Vec<(BindingId, bool)> {
            (program.entry_module().definitions())
                .filter_map(|(_, value)| match value.kind() {
                    ExprKind::Fn(lambda) => Some(lambda),
                    _ => None,
                })
                .flat_map(|lambda| &lambda.params)
                .map(|param| (param.binding, param.annotation.is_some()))
                .collect()
        }
    }

    #[test]
    fn a_type_is_written_on_its_parameter_alone_and_only_in_the_copy() {
        let program = ExpandedModule::of(AnnotationFixture::SOURCE);
        let before = AnnotationFixture::parameters(&program);
        let (lent, _) = before[3];
        let span = program.entry_module().items[0].span;
        let written = TypeExpr::new(TypeExprKind::Hole, span);
        let annotated = AnnotatedProgram::with([(lent, written)].into_iter()).of(&program);
        let expected: Vec<_> = (before.iter())
            .map(|(parameter, _)| (*parameter, *parameter == lent))
            .collect();
        assert_eq!(AnnotationFixture::parameters(&annotated), expected);
        assert_eq!(AnnotationFixture::parameters(&program), before);
    }
}
