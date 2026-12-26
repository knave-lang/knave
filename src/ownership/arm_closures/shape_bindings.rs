use rustc_hash::FxHashMap;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use crate::types::{GenericId, GenericParam, Type};

pub struct ShapeBindings<'p> {
    declared_function: ClosureShape<'p>,
    shapes: FxHashMap<GenericId, ClosureShape<'p>>,
}

impl<'p> ShapeBindings<'p> {
    pub fn new(declared_function: ClosureShape<'p>) -> Self {
        Self {
            declared_function,
            shapes: FxHashMap::default(),
        }
    }

    pub fn shape_as_written(ty: &Type) -> ClosureShape<'p> {
        let function = if ty.is_reference() {
            ClosureIdentity::BorrowedFunction
        } else {
            ClosureIdentity::FunctionPointer
        };
        Self::new(ClosureShape::Function(function)).instantiate(ty.referent())
    }

    pub fn of_parameters(params: &[GenericParam], shapes: &[ClosureShape<'p>]) -> Self {
        let generics = params.iter().map(|param| param.id);
        Self {
            declared_function: ClosureShape::Function(ClosureIdentity::FunctionPointer),
            shapes: generics.zip(shapes.iter().cloned()).collect(),
        }
    }

    pub fn bind(&mut self, declared: &Type, shape: &ClosureShape<'p>) {
        match declared.referent() {
            Type::Generic(generic) if shape.is_known() => {
                (self.shapes.entry(*generic)).or_insert_with(|| shape.clone());
            }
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
            Type::Function(..) => self.declared_function.clone(),
            Type::Named(owner, arguments) => {
                let parts = arguments.iter().map(|argument| self.instantiate(argument));
                ClosureShape::holder(*owner, parts.collect())
            }
            _ => ClosureShape::Unknown,
        }
    }

    pub fn shape_of(&self, generic: GenericId) -> ClosureShape<'p> {
        (self.shapes.get(&generic).cloned()).unwrap_or(ClosureShape::Unknown)
    }
}
