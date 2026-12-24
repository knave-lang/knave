use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use crate::types::{GenericId, GenericParam, Type};

#[derive(Default)]
pub struct ShapeBindings<'p> {
    shapes: FxHashMap<GenericId, ClosureShape<'p>>,
}

impl<'p> ShapeBindings<'p> {
    pub fn of_parameters(params: &[GenericParam], shapes: &[ClosureShape<'p>]) -> Self {
        let generics = params.iter().map(|param| param.id);
        Self {
            shapes: generics.zip(shapes.iter().cloned()).collect(),
        }
    }

    pub fn bind(&mut self, declared: &Type, shape: &ClosureShape<'p>) {
        match declared {
            Type::Generic(generic) if shape.is_known() => {
                (self.shapes.entry(*generic)).or_insert_with(|| shape.clone());
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.bind(inner, shape),
            Type::Named(owner, arguments) => {
                for (argument, part) in arguments.iter().zip(shape.parts_of(*owner)) {
                    self.bind(argument, part);
                }
            }
            _ => {}
        }
    }

    pub fn instantiate(&self, declared: &Type) -> ClosureShape<'p> {
        match declared {
            Type::Generic(generic) => self.shape_of(*generic),
            Type::Function(..) => ClosureShape::Function(ClosureIdentity::PlainFunction),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.instantiate(inner),
            Type::Named(owner, arguments) => {
                let parts = arguments.iter().map(|argument| self.instantiate(argument));
                ClosureShape::holder(*owner, parts.collect())
            }
            Type::Var(_) | Type::Primitive(_) | Type::TraitObject(_) => ClosureShape::Unknown,
        }
    }

    pub fn shape_of(&self, generic: GenericId) -> ClosureShape<'p> {
        (self.shapes.get(&generic).cloned()).unwrap_or(ClosureShape::Unknown)
    }
}
