use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::constructed_values::ConstructedValues;
use super::plain_arrays::PlainArrays;
use super::plan::EmitPlan;
use super::slice_types::SliceTypes;
use super::typed_locals::TypedLocals;
use crate::core::BindingId;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SliceForm {
    Cast,
    Index,
    Array,
}

pub(super) struct SliceForms<'a> {
    plan: &'a EmitPlan<'a>,
    types: SliceTypes<'a>,
    values: ConstructedValues<'a>,
    typed_locals: TypedLocals<'a>,
    plain: PlainArrays,
}

impl<'a> SliceForms<'a> {
    pub(super) fn of(program: &'a TypedProgram, plan: &'a EmitPlan<'a>, item: &TypedExpr) -> Self {
        Self {
            plan,
            types: SliceTypes::new(program),
            values: ConstructedValues::new(program, plan),
            typed_locals: TypedLocals::of(program, item),
            plain: PlainArrays::default(),
        }
    }

    pub(super) fn plain(&self) -> &PlainArrays {
        &self.plain
    }

    pub(super) fn keeping(self, plain: PlainArrays) -> Self {
        Self { plain, ..self }
    }

    pub(super) fn form(&self, array: &TypedExpr) -> SliceForm {
        let (Some(slice), Some(items)) = (self.types.borrowed(&array.ty), self.values.parts(array))
        else {
            return SliceForm::Array;
        };
        let stays_plain =
            self.plain.include(&self.values, array) || self.types.borrows_a_viewed_value(slice);
        if stays_plain {
            SliceForm::Array
        } else if self.types.is_nameable(slice) && items.iter().all(|item| self.has_its_type(item))
        {
            SliceForm::Cast
        } else if items.iter().all(|item| self.borrows_no_temporary(item)) {
            SliceForm::Index
        } else {
            SliceForm::Array
        }
    }

    fn has_its_type(&self, value: &TypedExpr) -> bool {
        self.types.is_fixed_by_any_value(&value.ty)
            || self.typed_locals.include(value)
            || self.calls_a_function_of_its_type(value)
            || match &value.kind {
                TypedExprKind::Leaf(leaf) => {
                    matches!(leaf, TypedLeaf::Literal(_) | TypedLeaf::Global(_))
                }
                TypedExprKind::Control(control) => control
                    .results()
                    .into_iter()
                    .all(|result| self.has_its_type(result)),
                _ => self.constructs_its_type(value),
            }
    }

    fn constructs_its_type(&self, value: &TypedExpr) -> bool {
        !self.plain.include(&self.values, value)
            && self
                .values
                .parts(value)
                .is_some_and(|parts| parts.into_iter().all(|part| self.has_its_type(part)))
    }

    fn calls_a_function_of_its_type(&self, value: &TypedExpr) -> bool {
        let Some(binding) = self.called_function(value) else {
            return false;
        };
        let result =
            self.plan
                .definition(binding)
                .and_then(|definition| match &definition.scheme.body {
                    Type::Function(_, _, result) => Some(result.as_ref()),
                    _ => None,
                });
        result.is_some_and(|result| {
            matches!(result, Type::Primitive(_) | Type::Named(..))
                && result.is_concrete()
                && self.types.is_nameable(result)
        })
    }

    fn borrows_no_temporary(&self, value: &TypedExpr) -> bool {
        self.types.holds_no_borrow(&value.ty)
            || self.calls_a_function_for_a_value(value)
            || match &value.kind {
                TypedExprKind::Leaf(leaf) => !matches!(leaf, TypedLeaf::Rust(_)),
                TypedExprKind::Fn(_) => true,
                TypedExprKind::Borrow(_, place) => {
                    matches!(place.kind, TypedExprKind::Leaf(TypedLeaf::Local(_)))
                }
                TypedExprKind::Control(control) => control
                    .results()
                    .into_iter()
                    .all(|result| self.borrows_no_temporary(result)),
                _ => self.constructs_without_a_temporary(value),
            }
    }

    fn calls_a_function_for_a_value(&self, value: &TypedExpr) -> bool {
        !matches!(value.ty, Type::Ref(..) | Type::Mut(..)) && self.called_function(value).is_some()
    }

    fn constructs_without_a_temporary(&self, value: &TypedExpr) -> bool {
        !matches!(value.ty, Type::Ref(..) | Type::Mut(..))
            && self.values.parts(value).is_some_and(|parts| {
                parts
                    .into_iter()
                    .all(|part| self.borrows_no_temporary(part))
            })
    }

    fn called_function(&self, value: &TypedExpr) -> Option<BindingId> {
        let callee = PassedCall::of(value)?.callee;
        let TypedExprKind::Leaf(TypedLeaf::Global(binding)) = callee.kind else {
            return None;
        };
        let is_function = matches!(
            CalleeDefinitions::new(self.plan).of(callee),
            CalleeDefinition::Function
        );
        is_function.then_some(binding)
    }
}
