use rustc_hash::FxHashMap;

use super::opaque_passage::OpaquePassage;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::emit::type_position::TypePosition;
use crate::emit::unnamed_type::UnnamedType;
use crate::ownership::TailLoop;
use crate::types::{
    OpaqueTypes, Type, TypeVar, TypedDefinition, TypedExpr, TypedLambda, TypedProgram,
};

pub(in crate::emit) struct OpaqueFunctions<'a> {
    templates: CalledTemplates<'a>,
    opaque_types: OpaqueTypes<'a>,
    passage: OpaquePassage<'a>,
    results: FxHashMap<TypeVar, Type>,
}

impl<'a> OpaqueFunctions<'a> {
    pub(in crate::emit) fn within(
        (program, plan): (&'a TypedProgram, &'a EmitPlan<'a>),
        definition: &TypedDefinition,
    ) -> Self {
        let types = program.declarations.types();
        Self {
            templates: CalledTemplates::new(program, plan),
            opaque_types: OpaqueTypes::new(types.rust_types()),
            passage: OpaquePassage::from_result_of((program, plan), definition),
            results: FxHashMap::default(),
        }
    }

    pub(in crate::emit) fn named_type(
        &mut self,
        definition: &Type,
        result_position: TypePosition,
    ) -> Type {
        match definition {
            Type::Function(kind, parameters, result) => {
                let result = self.named_part(result, result_position);
                Type::Function(*kind, parameters.clone(), Box::new(result))
            }
            _ => definition.clone(),
        }
    }

    fn named_part(&mut self, part: &Type, position: TypePosition) -> Type {
        if !position.allows_impl() {
            return part.clone();
        }
        match part {
            Type::Function(_, _, result) => self.stand_in_for_function(result),
            _ if self.opaque_types.is_opaque(part) => UnnamedType::placeholder(),
            _ => part.map_parts(|inner| self.named_part(inner, position.inner())),
        }
    }

    fn stand_in_for_function(&mut self, result: &Type) -> Type {
        let after_placeholder = self.results.len() + 1;
        let stand_in = TypeVar::new(after_placeholder);
        self.results.insert(stand_in, result.clone());
        Type::Var(stand_in)
    }

    pub(super) fn type_of_exits(&mut self, lambda: &TypedLambda, expected: &Type) -> Type {
        match lambda.body.tail() {
            Some(exit) if TailLoop::of_closure(lambda).is_some() => {
                self.with_open_parts(expected, &exit.ty)
            }
            _ => expected.clone(),
        }
    }

    pub(super) fn type_of_part(&mut self, built: &TypedExpr, declared: &Type, part: &Type) -> Type {
        match declared {
            Type::Named(..) if self.templates.called_by(built).is_none() => {
                self.with_open_parts(declared, part)
            }
            _ => declared.clone(),
        }
    }

    fn with_open_parts(&mut self, expected: &Type, actual: &Type) -> Type {
        match expected {
            Type::Var(known) if self.results.contains_key(known) => expected.clone(),
            Type::Var(_) | Type::Generic(_) => self.with_stand_ins(actual),
            Type::Named(owner, parts) => {
                let parts = (parts.iter().zip(actual.parts()))
                    .map(|(part, actual)| self.with_open_parts(part, actual));
                Type::Named(*owner, parts.collect())
            }
            _ => expected.clone(),
        }
    }

    fn with_stand_ins(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Function(_, _, result) => self.stand_in_for_function(result),
            _ => ty.map_parts(|part| self.with_stand_ins(part)),
        }
    }

    pub(super) fn result_of(&self, closure: &TypedExpr, expected: &Type) -> Type {
        match expected.referent() {
            Type::Function(_, _, result) => result.as_ref().clone(),
            Type::Var(stand_in) if self.passage.reaches(closure) => self.result_behind(*stand_in),
            _ => UnnamedType::placeholder(),
        }
    }

    pub(in crate::emit) fn returned_type_of<'e>(&self, closure: &'e TypedExpr) -> Option<&'e Type> {
        match &closure.ty {
            Type::Function(_, _, result) if self.passage.reaches(closure) => Some(result),
            _ => None,
        }
    }

    fn result_behind(&self, stand_in: TypeVar) -> Type {
        (self.results.get(&stand_in).cloned()).unwrap_or_else(UnnamedType::placeholder)
    }
}
