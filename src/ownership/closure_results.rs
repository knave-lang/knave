use super::signatures::HiddenResults;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, GenericId, HiddenValues, Pipelines, SchemeBindings, Type, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub struct ClosureResults<'a> {
    definitions: &'a DefinitionTable<'a>,
    program: &'a TypedProgram,
    pipelines: Pipelines<'a>,
    hidden: Option<HiddenResults<'a>>,
}

impl<'a> ClosureResults<'a> {
    pub fn new(program: &'a TypedProgram, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            definitions,
            program,
            pipelines: Pipelines::new(program.declarations.types().rust_types()),
            hidden: None,
        }
    }

    pub fn after_regions(self) -> Self {
        Self {
            hidden: Some(HiddenResults::new(self.program, self.definitions)),
            ..self
        }
    }

    pub fn program(&self) -> &'a TypedProgram {
        self.program
    }

    pub fn definition(&self, function: BindingId) -> Option<&'a TypedDefinition> {
        self.definitions.definition(function)
    }

    pub fn may_hold_a_closure(&self, ty: &Type) -> bool {
        self.pipelines.may_hold_a_closure(ty)
    }

    pub fn is_made_by(&self, function: BindingId) -> bool {
        (self.definitions.definition(function)).is_some_and(|definition| {
            self.returns_a_closure(definition) || self.hides_a_closure_in_its_result(definition)
        })
    }

    fn returns_a_closure(&self, definition: &TypedDefinition) -> bool {
        self.is_written_in_knave(definition)
            && Self::result_of(definition)
                .is_some_and(|result| matches!(result, Type::Function(..)))
    }

    fn hides_a_closure_in_its_result(&self, definition: &TypedDefinition) -> bool {
        self.hidden
            .and_then(|results| results.closures_from(definition).hidden())
            .is_some_and(HiddenValues::include_a_closure)
    }

    fn is_written_in_knave(&self, definition: &TypedDefinition) -> bool {
        definition.value.lambda_value().is_some()
            || (self.program.declarations.traits().methods())
                .get(&definition.binding)
                .is_some()
    }

    pub fn kept_by(&self, callee: &TypedExpr) -> Option<KeptClosures<'a>> {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind else {
            return None;
        };
        let definition = self.definitions.definition(function)?;
        let result = Self::result_of(definition).filter(|result| !result.holds_function())?;
        let bindings = SchemeBindings::new(&definition.scheme);
        let generics: Vec<GenericId> = (definition.scheme.params.iter().map(|param| param.id))
            .filter(|generic| result.mentions(*generic))
            .filter(|generic| {
                (bindings.of_parameter(&callee.ty, *generic))
                    .is_some_and(|held| self.may_hold_a_closure(&held))
            })
            .collect();
        (!generics.is_empty()).then(|| KeptClosures {
            parameters: definition.scheme.body.parameters().unwrap_or_default(),
            generics,
        })
    }

    fn result_of(definition: &TypedDefinition) -> Option<&Type> {
        match &definition.scheme.body {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }
}

pub struct KeptClosures<'a> {
    parameters: &'a [Type],
    generics: Vec<GenericId>,
}

pub enum HandedOver {
    ByValue,
    ByCalling,
}

impl KeptClosures<'_> {
    pub fn each_comes_from(&self, is_owned: impl Fn(usize, HandedOver) -> bool) -> bool {
        self.generics.iter().all(|generic| {
            (self.parameters.iter().enumerate()).any(|(position, parameter)| {
                HandedOver::through(parameter, *generic)
                    .is_some_and(|handed| is_owned(position, handed))
            })
        })
    }
}

impl HandedOver {
    fn through(parameter: &Type, generic: GenericId) -> Option<Self> {
        match parameter {
            Type::Function(_, _, result) => Self::holds(result, generic).then_some(Self::ByCalling),
            _ => Self::holds(parameter, generic).then_some(Self::ByValue),
        }
    }

    fn holds(ty: &Type, generic: GenericId) -> bool {
        ty.mentions(generic) && !ty.holds_function()
    }
}
