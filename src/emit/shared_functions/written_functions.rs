use std::cell::RefCell;
use std::iter;

use rustc_hash::FxHashMap;

use super::constructions::{Construction, ConstructionForm, ConstructionPart, ConstructionReader};
use super::function_places::FunctionPlaces;
use super::held_functions::HeldFunctions;
use super::held_sources::HeldSources;
use crate::emit::plan::EmitPlan;
use crate::emit::written_values::ExpressionAddress;
use crate::types::{
    Type, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedProgram,
};

pub(in crate::emit) struct WrittenFunctions<'a> {
    constructions: ConstructionReader<'a>,
    sources: HeldSources<'a>,
    read: RefCell<FxHashMap<ExpressionAddress, Option<HeldFunctions>>>,
}

impl<'a> WrittenFunctions<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            constructions: ConstructionReader::new(program, plan),
            sources: HeldSources::new(program, plan),
            read: RefCell::default(),
        }
    }

    pub(in crate::emit) fn of(&self, value: &TypedExpr) -> Option<HeldFunctions> {
        let address = ExpressionAddress::of(value);
        if let Some(held) = self.read.borrow().get(&address) {
            return held.clone();
        }
        let held = self.of_unread(value);
        self.read.borrow_mut().insert(address, held.clone());
        held
    }

    fn of_unread(&self, value: &TypedExpr) -> Option<HeldFunctions> {
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.sources.of_leaf(leaf, value),
            TypedExprKind::Fn(_) => self.sources.of_closure(value),
            TypedExprKind::Control(control) => self.of_control(control),
            TypedExprKind::Borrow(_, inner) => self.of(inner).map(|held| held.within(0)),
            TypedExprKind::Recur(_) => Some(HeldFunctions::default()),
            _ => self.of_construction(&self.constructions.read(value)?, &value.ty),
        }
    }

    fn of_control(&self, control: &TypedControl) -> Option<HeldFunctions> {
        let held = match control {
            TypedControl::Block(block) => self.of_block(block),
            TypedControl::If(_, then, otherwise) => {
                HeldFunctions::joined([self.of(then), self.of(otherwise)].into_iter())
            }
            TypedControl::Match(matched) => {
                HeldFunctions::joined(matched.arms.iter().map(|arm| self.of_block(&arm.body)))
            }
        };
        held.map(|held| held.coerced_at(&[]))
    }

    pub(in crate::emit) fn of_block(&self, block: &TypedBlock) -> Option<HeldFunctions> {
        block.tail().and_then(|tail| self.of(tail))
    }

    fn of_construction(&self, construction: &Construction, built: &Type) -> Option<HeldFunctions> {
        let mut held = self.of_parts(construction)?;
        let result = construction.result_places(built);
        let undecided = result.open_generics().collect::<Vec<_>>();
        held.extend(FunctionPlaces::from(undecided).into());
        Some(held.moved(|place| result.within_part(place)))
    }

    pub(in crate::emit) fn of_parts(&self, construction: &Construction) -> Option<HeldFunctions> {
        let parts = construction.parts_in_checking_order();
        let held = HeldFunctions::joined(parts.map(|part| self.of_part(construction, part)))?;
        Some(match construction.form() {
            ConstructionForm::Array if !self.expects_the_first_in_an_element(construction) => {
                held.coerced_at(&Self::ARRAY_ELEMENT)
            }
            ConstructionForm::Inserts => held.inserted(),
            _ => held,
        })
    }

    const ARRAY_ELEMENT: [usize; 1] = [0];

    fn expects_the_first_in_an_element(&self, array: &Construction) -> bool {
        let mut elements = array.parts_in_checking_order().map(|part| part.value);
        let first = elements.next().and_then(|first| self.of(first));
        let first = first.unwrap_or_default();
        elements
            .filter_map(|element| self.of_functions_expected_as_first(element))
            .any(|held| first.places().begin_apart_from(held.places(), &[]))
    }

    fn of_functions_expected_as_first(&self, element: &TypedExpr) -> Option<HeldFunctions> {
        match &element.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                let (first, later) = matched.arms.split_first()?;
                let later = (later.iter()).map(|arm| self.of_arm_expected_as_first(&arm.body));
                HeldFunctions::joined(iter::once(self.of_block(&first.body)).chain(later))
            }
            TypedExprKind::Control(_) => self.of(element),
            _ => Some(HeldFunctions::default()),
        }
    }

    fn of_arm_expected_as_first(&self, arm: &TypedBlock) -> Option<HeldFunctions> {
        match arm.items.as_slice() {
            [TypedBodyItem::Expr(only)] => self.of_functions_expected_as_first(only),
            _ => self.of_block(arm),
        }
    }

    pub(in crate::emit) fn of_part(
        &self,
        construction: &Construction,
        part: &ConstructionPart<'_>,
    ) -> Option<HeldFunctions> {
        let places = construction.part_places(part);
        if places.open_generics().next().is_none() {
            return Some(HeldFunctions::default());
        }
        let held = self.of(part.value);
        held.map(|held| held.moved(|place| places.among_generics(place)))
    }
}
