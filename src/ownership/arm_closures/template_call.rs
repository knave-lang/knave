use super::closure_shape::ClosureShape;
use super::shape_pair::ShapePair;
use crate::core::{TypeExpr, TypeExprKind};
use crate::types::Type;

pub struct TemplateCall<'c, 'p> {
    template: &'c Type,
    passed: &'c [ClosureShape<'p>],
}

impl<'c, 'p> TemplateCall<'c, 'p> {
    pub fn new(template: &'c Type, passed: &'c [ClosureShape<'p>]) -> Self {
        Self { template, passed }
    }

    pub fn chooses_its_functions(written: &TypeExpr) -> bool {
        Self::may_name_a_function(Self::written_result(written.where_body()))
    }

    fn written_result(written: &TypeExpr) -> &TypeExpr {
        match written.kind() {
            TypeExprKind::Function(_, _, result) => result,
            _ => written,
        }
    }

    fn may_name_a_function(written: &TypeExpr) -> bool {
        matches!(
            written.kind(),
            TypeExprKind::Function(..) | TypeExprKind::Hole
        ) || written.parts().into_iter().any(Self::may_name_a_function)
    }

    pub fn result(&self) -> ClosureShape<'p> {
        match self.template {
            Type::Function(_, _, result) => self.built(result),
            _ => ClosureShape::Unknown,
        }
    }

    fn built(&self, part: &Type) -> ClosureShape<'p> {
        if let Some(agreed) = self.agreed_by_parameters(part) {
            return agreed;
        }
        match part {
            Type::Named(owner, arguments) => {
                let parts = arguments.iter().map(|argument| self.built(argument));
                ClosureShape::holder(*owner, parts.collect())
            }
            _ => ClosureShape::Unknown,
        }
    }

    fn agreed_by_parameters(&self, part: &Type) -> Option<ClosureShape<'p>> {
        let parameters = self.template.parameters().unwrap_or_default();
        Self::agreed(part, parameters, self.passed)
    }

    fn agreed(
        part: &Type,
        types: &[Type],
        shapes: &[ClosureShape<'p>],
    ) -> Option<ClosureShape<'p>> {
        (types.iter().enumerate())
            .filter(|(_, ty)| ty.contains(part))
            .map(|(position, ty)| {
                let shape = shapes.get(position).unwrap_or(&ClosureShape::Unknown);
                Self::taken_out(part, ty, shape)
            })
            .reduce(|agreed, shape| ShapePair::new(&agreed, &shape).agreed())
    }

    fn taken_out(part: &Type, holder: &Type, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match holder.referent() {
            held if held == part => shape.clone(),
            Type::Named(owner, arguments) => Self::agreed(part, arguments, shape.parts_of(*owner))
                .unwrap_or(ClosureShape::Unknown),
            _ => ClosureShape::Unknown,
        }
    }
}
