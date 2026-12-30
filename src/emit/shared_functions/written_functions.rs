use std::cell::RefCell;
use std::iter;

use rustc_hash::FxHashMap;

use super::applications::{Application, ApplicationForm, ApplicationPart, ApplicationReader};
use super::function_places::FunctionPlaces;
use super::held_functions::HeldFunctions;
use super::sources::{ExpressionAddress, FunctionSources};
use crate::emit::plan::EmitPlan;
use crate::types::{
    Type, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedProgram,
};

pub(in crate::emit) struct WrittenFunctions<'a> {
    applications: ApplicationReader<'a>,
    sources: FunctionSources<'a>,
    read: RefCell<FxHashMap<ExpressionAddress, Option<HeldFunctions>>>,
}

impl<'a> WrittenFunctions<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            applications: ApplicationReader::new(program, plan),
            sources: FunctionSources::new(program, plan),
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
            TypedExprKind::Fn(lambda) => FunctionSources::of_closure(value, lambda),
            TypedExprKind::Control(control) => self.of_control(control, value),
            TypedExprKind::Borrow(_, inner) => self.of(inner).map(|held| held.within(0)),
            TypedExprKind::Recur(_) => Some(HeldFunctions::default()),
            _ => self.of_application(&self.applications.read(value)?, &value.ty),
        }
    }

    fn of_control(&self, control: &TypedControl, value: &TypedExpr) -> Option<HeldFunctions> {
        let held = match control {
            TypedControl::Block(_) if value.holds_written_type() => None,
            TypedControl::Block(block) => match value.let_block_value() {
                Some(bound) => self.of(bound),
                None => self.of_block(block),
            },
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

    fn of_application(&self, application: &Application, built: &Type) -> Option<HeldFunctions> {
        let mut held = self.of_parts(application)?;
        let result = application.result_places(built);
        let undecided = result.open_generics().collect::<Vec<_>>();
        held.extend(FunctionPlaces::from(undecided).into());
        let held = if self.are_typed_by_parts(application) {
            held.typed_by_arguments()
        } else {
            held
        };
        Some(held.moved(|place| result.within_part(place)))
    }

    pub(in crate::emit) fn of_parts(&self, application: &Application) -> Option<HeldFunctions> {
        let parts = application.parts_in_checking_order();
        let held = HeldFunctions::joined(parts.map(|(_, part)| self.of_part(application, part)))?;
        match application.form() {
            ApplicationForm::Array if !self.expects_the_first_in_an_element(application) => {
                Some(held.coerced_at(&Self::ARRAY_ELEMENT))
            }
            ApplicationForm::WrittenTemplate => None,
            _ => Some(held),
        }
    }

    const ARRAY_ELEMENT: [usize; 1] = [0];

    fn expects_the_first_in_an_element(&self, array: &Application) -> bool {
        let Some((first, later)) = array.parts().split_first() else {
            return false;
        };
        let first = self.of(first.value).unwrap_or_default();
        (later.iter())
            .filter_map(|part| self.of_functions_expected_as_first(part.value))
            .any(|held| first.places().begin_apart_from(held.places(), &[]))
    }

    fn of_functions_expected_as_first(&self, element: &TypedExpr) -> Option<HeldFunctions> {
        match &element.kind {
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                let (first, later) = matched.arms.split_first()?;
                let later = later
                    .iter()
                    .map(|arm| self.of_arm_expected_as_first(&arm.body));
                HeldFunctions::joined(iter::once(self.of_block(&first.body)).chain(later))
            }
            TypedExprKind::Control(_) => self.of(element),
            TypedExprKind::Call(..) => {
                self.of_arguments_expected_as_first(&self.applications.read(element)?, &element.ty)
            }
            _ => Some(HeldFunctions::default()),
        }
    }

    fn of_arguments_expected_as_first(
        &self,
        call: &Application,
        built: &Type,
    ) -> Option<HeldFunctions> {
        if self.expects_nothing_as_first(call) {
            return Some(HeldFunctions::default());
        }
        let result = call.result_places(built);
        let expected = (call.parts_in_checking_order())
            .skip_while(|(position, _)| !call.passes_result_type_to(*position));
        let held = HeldFunctions::joined(expected.map(|(_, part)| self.of_part(call, part)))?;
        Some(held.moved(|place| result.within_part(place)))
    }

    fn expects_nothing_as_first(&self, call: &Application) -> bool {
        match call.form() {
            ApplicationForm::WrittenTemplate => true,
            ApplicationForm::Method => self.holds_a_function(call, &call.parts()[0]),
            _ => false,
        }
    }

    fn are_typed_by_parts(&self, application: &Application) -> bool {
        match application.form() {
            ApplicationForm::Block | ApplicationForm::WrittenTemplate => true,
            ApplicationForm::Array | ApplicationForm::Fields => false,
            ApplicationForm::Call | ApplicationForm::Method => {
                let mut parts = application.parts_in_checking_order();
                let first = parts.find(|(_, part)| self.holds_a_function(application, part));
                first.is_some_and(|(first, _)| !application.passes_result_type_to(first))
            }
        }
    }

    fn holds_a_function(&self, application: &Application, part: &ApplicationPart<'_>) -> bool {
        let held = self.of_part(application, part).unwrap_or_default();
        held.places().all().next().is_some()
    }

    fn of_arm_expected_as_first(&self, arm: &TypedBlock) -> Option<HeldFunctions> {
        match arm.items.as_slice() {
            [TypedBodyItem::Expr(only)] => self.of_functions_expected_as_first(only),
            _ => self.of_block(arm),
        }
    }

    pub(in crate::emit) fn of_part(
        &self,
        application: &Application,
        part: &ApplicationPart<'_>,
    ) -> Option<HeldFunctions> {
        let places = application.part_places(part);
        if places.is_converted() {
            return None;
        }
        if places.open_generics().next().is_none() {
            return Some(HeldFunctions::default());
        }
        let held = match (&part.declared, &part.value.kind) {
            (Type::Function(..), TypedExprKind::Fn(lambda)) => self.of_declared_closure(lambda),
            (Type::Function(..), _) => None,
            _ => self.of(part.value),
        };
        held.map(|held| held.moved(|place| places.among_generics(place)))
    }

    fn of_declared_closure(&self, lambda: &TypedLambda) -> Option<HeldFunctions> {
        let result = self.of_block(&lambda.body)?;
        let mut held = result.within(lambda.params.len());
        held.extend(FunctionSources::of_parameter_types(lambda));
        Some(held)
    }
}
