use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::ownership::text::node_id::NodeId;
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::text_position::TextPositions;
use crate::types::{
    Bound, GenericId, GenericParam, TemplateName, Type, TypedDefinition, TypedExprKind,
    TypedModule, TypedProgram,
};

#[derive(Default)]
pub struct GenericTexts {
    params: FxHashMap<NodeId, GenericParam>,
}

impl GenericTexts {
    const NAMES: [&'static str; 8] = ["s", "t", "u", "v", "w", "x", "y", "z"];

    pub fn declare(program: &mut TypedProgram, table: &TextDecisionTable<'_>) -> Self {
        let mut texts = Self::default();
        let mut modules = std::mem::take(&mut program.modules);
        for definition in Self::definitions(&mut modules) {
            for class in Self::generic_classes(definition, table) {
                let param = GenericParam {
                    id: Self::next_id(program),
                    name: Self::free_name(definition),
                    bounds: Self::bounds(program),
                };
                program.generics.insert(param.id, param.clone());
                definition.scheme.params.push(param.clone());
                texts.params.insert(class, param);
            }
        }
        program.modules = modules;
        texts
    }

    pub fn register_views(&self, program: &mut TypedProgram) {
        if self.params.is_empty() {
            return;
        }
        let types = program.declarations.types();
        for row in types.text_views().over_generic_text().rows() {
            program.templates.borrows.register(
                TemplateName::Inline(row.template(), None),
                &row.generic_scheme(),
                types.rust_types(),
            );
        }
    }

    pub fn of_slot(&self, table: &TextDecisionTable<'_>, slot: &Slot) -> Option<Type> {
        let class = table.generic_class(slot)?;
        (self.params.get(&class)).map(|param| Type::Generic(param.id))
    }

    pub fn names(&self, generic: GenericId) -> bool {
        (self.params.values()).any(|param| param.id == generic)
    }

    fn definitions(modules: &mut [TypedModule]) -> impl Iterator<Item = &mut TypedDefinition> {
        (modules.iter_mut()).flat_map(|module| &mut module.definitions)
    }

    fn generic_classes(definition: &TypedDefinition, table: &TextDecisionTable<'_>) -> Vec<NodeId> {
        let TypedExprKind::Fn(lambda) = &definition.value.kind else {
            return Vec::new();
        };
        let mut classes = Vec::new();
        for parameter in &lambda.params {
            for path in TextPositions::elements(&parameter.ty) {
                let slot = Slot::new(SlotOwner::Parameter(parameter.binding), path);
                if let Some(class) = table.generic_class(&slot)
                    && !classes.contains(&class)
                {
                    classes.push(class);
                }
            }
        }
        classes
    }

    fn next_id(program: &TypedProgram) -> GenericId {
        (program.generics.keys().max()).map_or(GenericId::new(0), |last| last.following())
    }

    fn free_name(definition: &TypedDefinition) -> Rc<str> {
        let taken = |name: &str| {
            (definition.scheme.params.iter()).any(|param| param.name.eq_ignore_ascii_case(name))
        };
        (Self::NAMES.into_iter())
            .find(|name| !taken(name))
            .map_or_else(
                || format!("s{}", definition.scheme.params.len()).into(),
                Rc::from,
            )
    }

    fn bounds(program: &TypedProgram) -> Vec<Bound> {
        (program
            .declarations
            .types()
            .text_views()
            .over_generic_text()
            .bounds())
        .expect("the prelude views generic text")
        .to_vec()
    }
}
