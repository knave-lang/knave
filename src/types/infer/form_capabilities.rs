use std::rc::Rc;

use super::shared_variables::SharedVariables;
use crate::core::{BindingId, BindingKind, Expr, FieldLabel, RustTemplate, TypeExpr, VariantInfo};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::TextSpelling;
use crate::types::assumed_collections::CollectionAssumption;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::checker::TypeChecker;
use crate::types::collection::Collection;
use crate::types::collection_item::CollectionItem;
use crate::types::expectation::Expectation;
use crate::types::forms::{
    AnnotationLowering, ArgumentTyping, Bindings, ChildTyping, CollectionAssumptions,
    CollectionItems, CollectionLookups, ExpectedChildTyping, FieldMoves, FunctionFrames,
    GlobalReferences, IteratedArgument, IteratorShapes, KeyBorrows, LiteralChecks, LiteralUnknowns,
    LocalScope, LocalTypes, MacroOrigins, MapKeyRules, MapKeys, Obligations, OpenUnknowns,
    OperandTyping, OptionShapes, PairParts, PlaceReads, PlaceWrites, PlainTypeDisplays,
    RecurTargets, ReferentCollections, SchemeInstantiation, SliceShapes, StructBases,
    SyntheticCallSteps, SyntheticCalls, TemplateSchemes, TypeCoercions, TypeDisplays, TypeFitting,
    TypeTextRecords, TypeUnification, UnknownResolution, Unknowns, VariantArms, VariantSites,
    VectorShapes,
};
use crate::types::function_frame::FunctionFrame;
use crate::types::passing::{CalleePassing, SharedArguments};
use crate::types::positional_read::{PairPart, PositionalRead};
use crate::types::problems::TypeProblems;
use crate::types::recur_target::RecurTarget;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::templates::TemplateName;
use crate::types::ty::{Scheme, Type};
use crate::types::typed::{
    AssignmentPath, Borrow, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind,
};
use crate::types::unifier::{LiteralKind, UnifyError};
use crate::types::variant_arm_reference::VariantArmReference;
use crate::types::variant_site::VariantSite;

const UNREAD_POSITION_WITHOUT_CALLEE: usize = 0;

impl ChildTyping for TypeChecker {
    fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
        self.infer(child)
    }
}

impl ExpectedChildTyping for TypeChecker {
    fn type_child_against(
        &mut self,
        child: &Expr,
        expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        self.infer_against(child, expectation.expected, expectation.context)
    }
}

impl TypeFitting for TypeChecker {
    fn fit(
        &mut self,
        expectation: Expectation,
        found: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.unification().expect(expectation, found, span)
    }
}

impl MacroOrigins for TypeChecker {
    fn macro_name(&self, span: Span) -> Option<Rc<str>> {
        self.collected.macro_name(span)
    }
}

impl PlaceReads for TypeChecker {
    fn read_type(&self, value: &TypedExpr) -> Type {
        self.place_types().read(value)
    }

    fn changed_type(&self, value: &TypedExpr) -> Type {
        self.place_types().changed(value)
    }

    fn field_place(&self, value: &TypedExpr) -> Option<String> {
        self.passing_facts().field_place(value)
    }
}

impl Unknowns for TypeChecker {
    fn fresh(&mut self) -> Type {
        self.unifier.fresh()
    }
}

impl UnknownResolution for TypeChecker {
    fn resolve(&self, value: &Type) -> Type {
        self.unifier.resolve(value)
    }
}

impl OpenUnknowns for TypeChecker {
    fn is_open(&self, value: &Type) -> bool {
        matches!(value, Type::Var(var) if self.unifier.literal_kind(*var).is_none())
    }
}

impl Obligations for TypeChecker {
    fn require_copy(&mut self, value: &Type) {
        TypeChecker::require_copy(self, value);
    }
}

impl VariantSites for TypeChecker {
    fn variant_site(&mut self, binding: BindingId, expected: Option<&Type>) -> VariantSite {
        self.variant_candidates().variant_site(binding, expected)
    }

    fn is_result_ok(&self, info: VariantInfo) -> bool {
        self.declarations
            .types()
            .enums
            .variant_shape(info)
            .is_result_ok()
    }

    fn field_labels(
        &self,
        info: VariantInfo,
        given: &[(FieldLabel, Expr)],
    ) -> Option<Vec<Rc<str>>> {
        self.declarations
            .types()
            .enums
            .variant_shape(info)
            .field_labels(given)
    }
}

impl OperandTyping for TypeChecker {
    fn type_operand(&mut self, operand: &Expr) -> Result<TypedExpr, Diagnostic> {
        self.infer(operand)
    }
}

impl TypeTextRecords for TypeChecker {
    fn note_type_text(&mut self) {
        self.records.holds_infer_forms = true;
    }
}

impl AnnotationLowering for TypeChecker {
    fn lower_annotation(&mut self, annotation: &TypeExpr) -> Result<Type, Diagnostic> {
        self.written_types().lower_without_generics(annotation)
    }
}

impl LocalScope for TypeChecker {
    fn bind_local(&mut self, binding: BindingId, ty: Type) {
        self.scope.locals_mut().bind(binding, ty);
    }
}

impl LocalTypes for TypeChecker {
    fn local_type(&self, binding: BindingId) -> Type {
        self.scope.locals().type_of(binding)
    }
}

impl VectorShapes for TypeChecker {
    fn nested_vector_of(&self, depth: usize, element: &Type) -> Type {
        self.prelude_types().nested_vector_of(depth, element)
    }
}

impl IteratorShapes for TypeChecker {
    fn iterator_of(&self, item: Type) -> Type {
        self.prelude_types().iterator_type(item)
    }
}

impl OptionShapes for TypeChecker {
    fn option_of(&self, value: Type) -> Type {
        self.prelude_types().option_type(value)
    }
}

impl SliceShapes for TypeChecker {
    fn slice_of(&self, element: Type) -> Type {
        self.prelude_types().slice_of(element)
    }
}

impl CollectionLookups for TypeChecker {
    fn collection_of(&self, ty: &Type) -> Option<Collection> {
        Collection::of(ty, &self.declarations.types().rust_types)
    }
}

impl CollectionItems for TypeChecker {
    fn resolved_collection_item(&self, ty: &Type) -> Option<CollectionItem> {
        IteratedArgument::collection_item(self, ty)
    }
}

impl ReferentCollections for TypeChecker {
    fn collection_of_referent(&self, ty: &Type) -> Option<Collection> {
        Collection::of_referent(ty, &self.declarations.types().rust_types)
    }
}

impl MapKeys for TypeChecker {
    fn require_map_key(&mut self, map: &Collection, span: Span) {
        MapKeyRules::new(self).check_map_key(map, span);
    }
}

impl KeyBorrows for TypeChecker {
    fn require_key_borrow(&mut self, map: &Collection, query: &Type, span: Span) {
        MapKeyRules::new(self).check_borrow(map, query, span);
    }
}

impl StructBases for TypeChecker {
    fn explain_struct_base(&self, error: Diagnostic, base: &Type) -> Diagnostic {
        self.point_struct_base_to_fields(error, base)
    }
}

impl FieldMoves for TypeChecker {
    fn moved_base(&mut self, base: TypedExpr) -> TypedExpr {
        self.moved_field_base(base)
    }
}

impl LiteralUnknowns for TypeChecker {
    fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.unifier.fresh_literal(kind)
    }
}

impl LiteralChecks for TypeChecker {
    fn is_literal(&self, value: &Type) -> bool {
        TypeChecker::is_literal(self, value)
    }
}

impl TemplateSchemes for TypeChecker {
    fn lower_template(&mut self, template: &RustTemplate) -> Result<Scheme, Diagnostic> {
        let lowered = self.written_schemes().lower_inline_template(template)?;
        Ok(lowered.reported_into(&mut self.diagnostics))
    }

    fn register_inline(&mut self, text: &Rc<str>, scheme: &Scheme) {
        let rust_types = &self.declarations.types().rust_types;
        self.records
            .template_borrows
            .register(TemplateName::Inline(text), scheme, rust_types);
    }
}

impl SchemeInstantiation for TypeChecker {
    fn instantiate(&mut self, scheme: &Scheme) -> Type {
        self.instantiation().instantiate(scheme)
    }
}

impl Bindings for TypeChecker {
    fn binding_name(&self, binding: BindingId) -> String {
        self.bindings.get(binding).name().to_string()
    }

    fn binding_kind(&self, binding: BindingId) -> BindingKind {
        self.bindings.get(binding).kind()
    }
}

impl VariantArms for TypeChecker {
    fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference> {
        self.scope.locals().variant_arm(binding)
    }
}

impl GlobalReferences for TypeChecker {
    fn is_unchecked(&self, binding: BindingId) -> bool {
        self.unchecked.contains(&binding)
    }

    fn selfless_method_problem(
        &self,
        binding: BindingId,
        name: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let method = self
            .collected
            .checking_facts
            .selfless_methods
            .get(binding)?;
        let scheme = self
            .schemes
            .get(&binding)
            .expect("a trait method has a scheme before any call");
        let replacement = (self.display().with_text(TextSpelling::Representation))
            .scheme(&ReceiverScheme::new(scheme, method.trait_binding()).written());
        Some(TypeProblems::selfless_method_call(
            self.bindings.get(method.trait_binding()).name(),
            name,
            &replacement,
            span,
            method.signature(),
        ))
    }

    fn global_type(&mut self, binding: BindingId) -> Type {
        TypeChecker::global_type(self, binding)
    }
}

impl RecurTargets for TypeChecker {
    fn recur_target(&self) -> RecurTarget {
        self.scope
            .frame()
            .expect("expansion checks that `recur` is inside a function")
            .recur_target()
            .clone()
    }
}

impl FunctionFrames for TypeChecker {
    fn within_frame<T>(&mut self, frame: FunctionFrame, body: impl FnOnce(&mut Self) -> T) -> T {
        let enclosing = self.scope.enter_frame(frame);
        let result = body(self);
        self.scope.restore_frame(enclosing);
        result
    }
}

impl ArgumentTyping for TypeChecker {
    fn type_arguments(
        &mut self,
        callee: Option<&TypedExpr>,
        parameters: &[Type],
        arguments: &[Expr],
    ) -> Result<Vec<TypedArgument>, Diagnostic> {
        let shared =
            SharedVariables::of(parameters, &self.unifier, &self.declarations.traits().table);
        let mut typed_arguments = self.infer_arguments(callee, parameters, arguments, &shared)?;
        SharedArguments::new(self, callee).pass(shared.groups(), &mut typed_arguments)?;
        Ok(typed_arguments)
    }

    fn pass_first_argument(
        &mut self,
        callee: &TypedExpr,
        parameters: &[Type],
        value: &TypedExpr,
    ) -> Result<Borrow, Diagnostic> {
        CalleePassing::new(self).pass_call_argument(
            &ArgumentSite::first_of(callee),
            &parameters[ArgumentSite::FIRST_POSITION],
            value,
        )
    }
}

impl TypeCoercions for TypeChecker {
    fn coerces(&mut self, expected: &Type, found: &Type, span: Span) -> bool {
        self.unification().coerces(expected, found, span)
    }
}

impl PairParts for TypeChecker {
    fn pair_part(&self, read: &PositionalRead, pair: &Type) -> Option<PairPart> {
        read.pair_part(pair, &self.declarations.types().rust_types)
    }

    fn read_part(&self, part: PairPart, pair: TypedExpr) -> TypedExpr {
        part.read(pair, |part| self.passing_facts().holds_copy_value(part))
    }
}

impl SyntheticCalls for TypeChecker {
    fn type_synthetic_call(&mut self, call: SyntheticCall<'_>) -> Result<TypedExpr, Diagnostic> {
        let SyntheticSignature {
            template,
            parameters,
            result,
        } = call.signature;
        self.synthetic_call_with_value(
            template,
            parameters,
            result,
            call.value,
            call.arguments,
            call.span,
        )
    }
}

impl SyntheticCallSteps for TypeChecker {
    fn pass_argument(&mut self, parameter: &Type, value: &TypedExpr) -> Result<Borrow, Diagnostic> {
        let site = ArgumentSite::without_callee(UNREAD_POSITION_WITHOUT_CALLEE);
        CalleePassing::new(self).pass_call_argument(&site, parameter, value)
    }

    fn finish_call(
        &mut self,
        signature: SyntheticSignature<'_>,
        arguments: Vec<TypedArgument>,
        span: Span,
    ) -> TypedExpr {
        self.finish_synthetic_call(signature, arguments, span)
    }
}

impl PlaceWrites for TypeChecker {
    fn type_place_write(
        &mut self,
        call: SyntheticCall<'_>,
        path: AssignmentPath,
    ) -> Result<TypedExpr, Diagnostic> {
        let written = self.type_synthetic_call(call)?;
        let TypedExprKind::Call(template, arguments) = written.kind else {
            unreachable!("a synthetic call types as a call")
        };
        Ok(TypedExpr {
            kind: TypedExprKind::Assign(Box::new(TypedAssignment::new(path, *template, arguments))),
            ty: written.ty,
            span: written.span,
        })
    }
}

impl TypeUnification for TypeChecker {
    fn unify(&mut self, left: &Type, right: &Type, span: Span) -> Result<(), UnifyError> {
        self.unifier.unify(left, right, span)
    }
}

impl TypeDisplays for TypeChecker {
    fn describe(&mut self, ty: &Type) -> String {
        self.unification().describe(ty)
    }
}

impl PlainTypeDisplays for TypeChecker {
    fn show(&self, ty: &Type) -> String {
        self.display().show(ty)
    }
}

impl CollectionAssumptions for TypeChecker {
    fn assume_unknown_collection(&mut self, target: &TypedExpr, assumption: CollectionAssumption) {
        MapKeyRules::new(self).note_unknown_collection(target, assumption);
    }
}

struct ReceiverScheme<'s> {
    scheme: &'s Scheme,
    trait_binding: BindingId,
}

impl<'s> ReceiverScheme<'s> {
    fn new(scheme: &'s Scheme, trait_binding: BindingId) -> Self {
        Self {
            scheme,
            trait_binding,
        }
    }

    fn written(&self) -> Scheme {
        let Type::Function(kind, parameters, result) = &self.scheme.body else {
            return self.scheme.clone();
        };
        let mut params = self.scheme.params.clone();
        let receiver = params.remove(self.receiver_position());
        let receiver = Type::shared(Type::Generic(receiver.id));
        let parameters = std::iter::once(receiver)
            .chain(parameters.iter().cloned())
            .collect();
        Scheme {
            lifetimes: self.scheme.lifetimes.clone(),
            params,
            body: Type::Function(*kind, parameters, result.clone()),
        }
    }

    fn receiver_position(&self) -> usize {
        self.scheme
            .params
            .iter()
            .position(|param| {
                param
                    .bounds
                    .iter()
                    .any(|bound| bound.binding == self.trait_binding)
            })
            .expect("a trait method's scheme binds its trait's `self`")
    }
}
