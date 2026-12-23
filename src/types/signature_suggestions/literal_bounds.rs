use crate::core::PrimitiveType;
use crate::types::open_literals::OpenProgram;
use crate::types::ty::{Bound, GenericId, GenericParam, Scheme, Type};

pub(in crate::types) struct LiteralBounds<'a> {
    program: OpenProgram<'a>,
}

impl<'a> LiteralBounds<'a> {
    pub(in crate::types) fn new(program: OpenProgram<'a>) -> Self {
        Self { program }
    }

    pub(in crate::types) fn added_to(&self, scheme: Scheme) -> Scheme {
        let params = (scheme.params.iter())
            .map(|param| self.bounded(param))
            .collect();
        Scheme { params, ..scheme }
    }

    pub(in crate::types) fn accept(&self, generic: GenericId, default: PrimitiveType) -> bool {
        (self.program.literal_kind(generic)).is_some_and(|literal| literal.accepts(default))
    }

    fn bounded(&self, param: &GenericParam) -> GenericParam {
        let mut bounded = param.clone();
        let literal_bound = self.bound_of(param.id).filter(|bound| {
            !param
                .bounds
                .iter()
                .any(|known| known.binding == bound.binding)
        });
        bounded.bounds.extend(literal_bound);
        bounded
    }

    fn bound_of(&self, generic: GenericId) -> Option<Bound> {
        let literal = self.program.literal_kind(generic)?;
        let accepted: Vec<Type> = PrimitiveType::all()
            .filter(|primitive| literal.accepts(*primitive))
            .map(Type::Primitive)
            .collect();
        let traits = self.program.typed().declarations.traits().table();
        traits.implemented_exactly_by(&accepted).map(Bound::plain)
    }
}
