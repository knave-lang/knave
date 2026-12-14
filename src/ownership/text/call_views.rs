use rustc_hash::FxHashMap;

use super::argument_view::ArgumentView;
use crate::core::PrimitiveType;
use crate::types::{Borrow, GenericBinding, GenericId, Type, TypedArgument, TypedExpr};

pub struct GroupViews {
    pub nodes: Vec<ArgumentView>,
    pub passed: Vec<usize>,
}

#[derive(Default)]
pub struct CallViews {
    generics: Vec<GenericId>,
    nodes: Vec<ArgumentView>,
    passed: Vec<usize>,
}

impl CallViews {
    pub fn add(&mut self, generic: GenericId, group: GroupViews) {
        self.generics.push(generic);
        self.nodes.extend(group.nodes);
        self.passed.extend(group.passed);
    }

    pub fn is_empty(&self) -> bool {
        self.generics.is_empty()
    }

    pub fn nodes(&self) -> &[ArgumentView] {
        &self.nodes
    }

    pub fn place(&self, declared: &Type, callee: &mut TypedExpr, arguments: &mut [TypedArgument]) {
        for position in &self.passed {
            arguments[*position].borrow = Borrow::None;
        }
        for node in &self.nodes {
            node.place(arguments);
        }
        callee.ty = self.viewed_instance(declared, &callee.ty);
    }

    pub fn viewed_result(&self, declared: &Type, result: &Type) -> Type {
        let Type::Function(_, _, declared_result) = declared else {
            return result.clone();
        };
        self.viewed_instance(declared_result, result)
    }

    fn viewed_instance(&self, declared: &Type, instantiated: &Type) -> Type {
        let bound = GenericBinding::of(declared, instantiated).into_bound();
        self.generics
            .iter()
            .filter_map(|generic| Some((*generic, bound.get(generic)?)))
            .fold(instantiated.clone(), |instance, (generic, text)| {
                let viewed = FxHashMap::from_iter([(generic, ViewedText::of(text))]);
                instance
                    .restore_generic(declared, generic)
                    .substitute(&viewed)
            })
    }
}

struct ViewedText;

impl ViewedText {
    fn of(ty: &Type) -> Type {
        match ty {
            Type::Primitive(PrimitiveType::String) => Type::Primitive(PrimitiveType::Str),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::of(inner))),
            Type::Named(binding, arguments) => {
                Type::Named(*binding, arguments.iter().map(Self::of).collect())
            }
            other => other.clone(),
        }
    }
}
