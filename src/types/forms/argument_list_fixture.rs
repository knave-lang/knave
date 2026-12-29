use super::form_fixtures::FormFixtures;
use super::{
    BorrowedStringViews, CalleePassings, CalleeTexts, ChangeNotes, ChangedParameters, ChildTyping,
    ClosureArguments, CopiedOptions, ExpectedChildTyping, ExpectedFunction, FunctionCopying,
    FunctionValues, IteratedArguments, Obligations, ParameterSharing, PendingBorrows, PlaceReads,
    ShallowResolution, SharedPassingRules, SyntheticCall, TypeFitting, UnknownResolution,
};
use crate::core::{BindingId, Expr, Lambda, Literal};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::TraitTable;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::bounds::BoundOrigins;
use crate::types::expectation::Expectation;
use crate::types::passing::{
    SharedGroup, SharedMemberPassing, SharedVariableGroup, SharedVariables,
};
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};
use crate::types::unifier::Unifier;
use crate::types::written_parameters::WrittenExtent;

#[derive(Default)]
pub(in crate::types) struct ArgumentListFixture {
    unifier: Unifier,
    traits: TraitTable,
    holds_box_objects: bool,
    guiding_types: Vec<Type>,
    passed_positions: Vec<usize>,
    noted_calls: usize,
}

impl ArgumentListFixture {
    const TEMPLATE: &str = "template({0})";

    pub(in crate::types) fn holding_box_objects() -> Self {
        Self {
            holds_box_objects: true,
            ..Self::default()
        }
    }

    pub(in crate::types) fn argument() -> Expr {
        FormFixtures::leaf(Literal::Bool(true))
    }

    fn typed_argument() -> TypedExpr {
        FormFixtures::typed_leaf(Literal::Bool(true), Type::bool())
    }

    pub(in crate::types) fn unknown() -> Type {
        Type::Var(TypeVar::new(0))
    }

    pub(in crate::types) fn synthetic_call<'a>(
        parameters: Vec<Type>,
        arguments: &'a [Expr],
    ) -> SyntheticCall<'a> {
        SyntheticCall {
            signature: SyntheticSignature {
                template: Self::TEMPLATE,
                parameters,
                result: Self::unknown(),
            },
            value: Self::typed_argument(),
            arguments,
            span: FormFixtures::span(),
        }
    }

    pub(in crate::types) fn guiding_types(&self) -> &[Type] {
        &self.guiding_types
    }

    pub(in crate::types) fn passed_positions(&self) -> &[usize] {
        &self.passed_positions
    }

    pub(in crate::types) fn noted_calls(&self) -> usize {
        self.noted_calls
    }
}

impl ChildTyping for ArgumentListFixture {
    fn type_child(&mut self, _child: &Expr) -> Result<TypedExpr, Diagnostic> {
        Ok(Self::typed_argument())
    }
}

impl ExpectedChildTyping for ArgumentListFixture {
    fn type_child_guided_by(
        &mut self,
        _child: &Expr,
        expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        self.guiding_types.push(expectation.expected.clone());
        Ok(Self::typed_argument())
    }

    fn type_child_against(
        &mut self,
        _child: &Expr,
        _expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        unreachable!("an argument list fits no argument itself")
    }
}

impl ClosureArguments for ArgumentListFixture {
    fn type_closure_argument(
        &mut self,
        _lambda: &Lambda,
        _span: Span,
        _expected: ExpectedFunction<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        unreachable!("the fixture passes no closure")
    }
}

impl FunctionValues for ArgumentListFixture {
    fn contains_box_object(&mut self, _ty: &Type) -> bool {
        self.holds_box_objects
    }

    fn wrap_function_value(
        &mut self,
        _parameter: &Type,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        Ok(value)
    }
}

impl IteratedArguments for ArgumentListFixture {
    fn iterate_argument(
        &mut self,
        _parameter: &Type,
        _site: &ArgumentSite<'_>,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        Ok(value)
    }
}

impl CopiedOptions for ArgumentListFixture {
    fn returned_parameter_positions(&self, _arguments: &[Expr]) -> &[usize] {
        &[]
    }

    fn default_beside_lent_copy(
        &self,
        _parameters: &[Type],
        _position: usize,
        _option: &TypedExpr,
    ) -> Option<usize> {
        None
    }

    fn copy_out_if_allowed_beside(
        &mut self,
        _default: &TypedExpr,
        _option: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        unreachable!("the fixture passes no option")
    }
}

impl CalleePassings for ArgumentListFixture {
    fn pass_call_argument(
        &mut self,
        site: &ArgumentSite<'_>,
        _parameter: &Type,
        _value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        self.passed_positions.push(site.position);
        Ok(Borrow::None)
    }
}

impl ChangeNotes for ArgumentListFixture {
    fn note_mutable_borrow(&mut self) {
        unreachable!("the fixture borrows nothing")
    }

    fn note_call(&mut self, _callee: &TypedExpr) {
        self.noted_calls += 1;
    }
}

impl ChangedParameters for ArgumentListFixture {
    fn changes_parameter_at(&self, _function: BindingId, _position: usize) -> bool {
        unreachable!("the fixture shares no type variable")
    }
}

impl PendingBorrows for ArgumentListFixture {
    fn pending_referent(&self, _value: &Type) -> Option<Type> {
        unreachable!("the fixture shares no type variable")
    }

    fn note_changed_field(&mut self, _changed: &Type) {
        unreachable!("the fixture shares no type variable")
    }
}

impl Obligations for ArgumentListFixture {
    fn require_copy(&mut self, _value: &Type, _origins: BoundOrigins) {
        unreachable!("the fixture shares no type variable")
    }
}

impl ParameterSharing for ArgumentListFixture {
    fn shared_variables(&self, parameters: &[Type]) -> SharedVariables {
        SharedVariables::of(parameters, &self.unifier, &self.traits)
    }
}

impl SharedPassingRules for ArgumentListFixture {
    fn shared_variable_group<'g>(
        &'g self,
        _group: &'g SharedGroup,
        _callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g> {
        unreachable!("the fixture shares no type variable")
    }

    fn shared_member_passing<'g>(
        &'g self,
        _callee: Option<&'g TypedExpr>,
    ) -> SharedMemberPassing<'g> {
        unreachable!("the fixture shares no type variable")
    }
}

impl BorrowedStringViews for ArgumentListFixture {
    fn view_borrowed_strings_beside_views(
        &mut self,
        _positions: impl Iterator<Item = usize> + Clone,
        _arguments: &mut [TypedArgument],
    ) -> Result<(), Diagnostic> {
        unreachable!("the fixture shares no type variable")
    }
}

impl TypeFitting for ArgumentListFixture {
    fn fit(
        &mut self,
        _expectation: Expectation,
        _found: &Type,
        _span: Span,
    ) -> Result<(), Diagnostic> {
        unreachable!("the fixture shares no type variable")
    }
}

impl PlaceReads for ArgumentListFixture {
    fn read_type(&self, _value: &TypedExpr) -> Type {
        unreachable!("the fixture shares no type variable")
    }

    fn changed_type(&self, _value: &TypedExpr) -> Type {
        unreachable!("the fixture shares no type variable")
    }

    fn field_place(&self, _value: &TypedExpr) -> Option<String> {
        unreachable!("the fixture shares no type variable")
    }
}

impl ShallowResolution for ArgumentListFixture {
    fn shallow(&self, value: &Type) -> Type {
        value.clone()
    }
}

impl UnknownResolution for ArgumentListFixture {
    fn resolve(&self, value: &Type) -> Type {
        if *value == Self::unknown() {
            Type::bool()
        } else {
            value.clone()
        }
    }
}

impl FunctionCopying for ArgumentListFixture {
    fn copy_bound_function(&self, value: TypedExpr) -> TypedExpr {
        value
    }

    fn binds_function(&self, _value: &TypedExpr) -> bool {
        false
    }
}

impl CalleeTexts for ArgumentListFixture {
    fn written_parameter(&self, _callee: &TypedExpr, _position: usize) -> WrittenExtent {
        WrittenExtent::Whole
    }

    fn annotates_function(&self, _callee: &TypedExpr, _position: usize) -> bool {
        false
    }
}
