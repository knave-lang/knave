use std::rc::Rc;

use super::argument_passing::ArgumentPassing;
use super::passing_facts::PassingFacts;
use super::passing_tables::PassingTables;
use super::shared_call::SharedCall;
use super::shared_group::SharedGroup;
use super::shared_member_passing::SharedMemberPassing;
use super::shared_variable_group::SharedVariableGroup;
use super::view_argument_borrows::ViewArgumentBorrows;
use crate::core::{
    BindingId, ClosureKind, PrimitiveType, ReferenceKind, RustTemplate, TextOrigin, TypeExpr,
    TypeExprKind,
};
use crate::source::{SourceId, Span};
use crate::types::borrow_rules::BorrowRules;
use crate::types::callee_borrows::CalleeBorrows;
use crate::types::collected_facts::CollectedFacts;
use crate::types::copy_requirement::CopyRequirement;
use crate::types::declarations::DeclarationsFixture;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::group_depths::GroupDepths;
use crate::types::locals::Locals;
use crate::types::pattern_typing::PatternTyping;
use crate::types::pending::PendingBorrow;
use crate::types::place_types::PlaceTypes;
use crate::types::reference_depth::ReferenceDepth;
use crate::types::reopened_positions::ReopenedPositions;
use crate::types::string_views::StringViews;
use crate::types::templates::TemplateBorrows;
use crate::types::try_conversion::TryConversion;
use crate::types::ty::{Bound, GenericId, Type};
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unifier::{LiteralKind, Unifier};
use crate::types::variant_candidates::VariantCandidates;
use crate::types::written_argument::WrittenArgument;

pub(in crate::types) struct PassingFixture {
    declarations: DeclarationsFixture,
    collected: CollectedFacts,
    unifier: Unifier,
    deferred: DeferredDecisions,
    templates: TemplateBorrows,
}

impl PassingFixture {
    const SOURCE: &'static str = "
        (defn main () (do (the (result i64 (parse-error i64)) (parse \"7\"))))";
    pub(in crate::types) const BORROWING_SECOND: &'static str = "{0} == {&1}";
    pub(in crate::types) const BORROWING_BOTH: &'static str = "{&0} == {&1}";

    pub(in crate::types) fn new() -> Self {
        Self::of_source(Self::SOURCE)
    }

    pub(in crate::types) fn of_source(source: &str) -> Self {
        let declarations = DeclarationsFixture::new(source);
        let collected = CollectedFacts {
            copy_trait: Some(declarations.trait_named("copy")),
            ..CollectedFacts::default()
        };
        Self {
            declarations,
            collected,
            unifier: Unifier::default(),
            deferred: DeferredDecisions::default(),
            templates: TemplateBorrows::default(),
        }
    }

    pub(in crate::types) fn argument_passing(&mut self) -> ArgumentPassing<'_> {
        let (tables, unifier, deferred) = self.split();
        ArgumentPassing::new(tables, unifier, deferred)
    }

    pub(in crate::types) fn view_argument_borrows(&mut self) -> ViewArgumentBorrows<'_> {
        let (tables, unifier, _) = self.split();
        let types = tables.declarations.types();
        ViewArgumentBorrows::new(types, &tables.collected.body_held_types, unifier)
    }

    pub(in crate::types) fn variant_candidates(&mut self) -> VariantCandidates<'_> {
        let (tables, unifier, _) = self.split();
        VariantCandidates::new(tables, unifier)
    }

    pub(in crate::types) fn pattern_typing<'f>(
        &'f mut self,
        locals: &'f mut Locals,
    ) -> PatternTyping<'f> {
        let (tables, unifier, _) = self.split();
        PatternTyping::new(tables, unifier, locals)
    }

    pub(in crate::types) fn try_conversion(&mut self) -> TryConversion<'_> {
        let (tables, unifier, deferred) = self.split();
        TryConversion::new(tables, unifier, deferred)
    }

    pub(in crate::types) fn binding(&self, name: &str) -> BindingId {
        self.declarations.binding(name)
    }

    pub(in crate::types) fn rules(&mut self) -> BorrowRules<'_, '_> {
        let (tables, unifier, _) = self.split();
        BorrowRules::new(tables, unifier)
    }

    pub(in crate::types) fn passed(&mut self, parameter: &Type, argument: &Type) -> Borrow {
        self.rules()
            .pass_types(parameter, argument, Self::span())
            .expect("the types fit")
    }

    pub(in crate::types) fn refuses(&mut self, parameter: &Type, argument: &Type) -> bool {
        self.rules()
            .pass_types(parameter, argument, Self::span())
            .is_err()
    }

    pub(in crate::types) fn passed_to_variable_bounded_by(
        &mut self,
        bound: Bound,
        argument: &Type,
    ) -> Borrow {
        let parameter = self.unifier.variables().fresh();
        let Type::Var(var) = parameter else {
            unreachable!("fresh makes a variable")
        };
        self.unifier.variables().state_mut(var).bounds.add(bound);
        self.passed(&parameter, argument)
    }

    pub(in crate::types) fn pending_borrow(var: &Type, argument: Type) -> PendingBorrow {
        let Type::Var(var) = var else {
            unreachable!("a pending borrow waits on a variable")
        };
        PendingBorrow {
            var: *var,
            argument,
            span: Self::span(),
        }
    }

    pub(in crate::types) fn reopened_positions(&mut self) -> ReopenedPositions<'_> {
        let (tables, unifier, deferred) = self.split();
        ReopenedPositions::new(tables, unifier, deferred)
    }

    pub(in crate::types) fn reopened_result(&mut self, pinned: Type) -> Type {
        let function = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(pinned));
        let reopened = (self.reopened_positions()).reopen_borrowed_copies(function, Self::span());
        let Type::Function(_, _, result) = reopened else {
            unreachable!("a function stays a function")
        };
        *result
    }

    pub(in crate::types) fn copy_requirement(&mut self) -> CopyRequirement<'_> {
        let (tables, unifier, _) = self.split();
        CopyRequirement::new(tables.collected.copy_trait, unifier)
    }

    pub(in crate::types) fn facts(&mut self) -> PassingFacts<'_> {
        let (tables, unifier, _) = self.split();
        PassingFacts::new(tables, unifier)
    }

    pub(in crate::types) fn declare_generic(&mut self, generic: GenericId, bounds: Vec<Bound>) {
        self.declarations.declare_generic(generic, bounds);
    }

    pub(in crate::types) fn unifier(&mut self) -> &mut Unifier {
        &mut self.unifier
    }

    pub(in crate::types) fn deferred(&self) -> &DeferredDecisions {
        &self.deferred
    }

    pub(in crate::types) fn copy_trait(&self) -> BindingId {
        self.trait_named("copy")
    }

    pub(in crate::types) fn trait_named(&self, name: &str) -> BindingId {
        self.declarations.trait_named(name)
    }

    pub(in crate::types) fn literal(&mut self) -> Type {
        self.unifier.variables().fresh_literal(LiteralKind::Integer)
    }

    pub(in crate::types) fn local(&self, ty: Type) -> TypedExpr {
        let main = self.declarations.binding("main");
        Self::expression(TypedExprKind::Leaf(TypedLeaf::Local(main)), ty)
    }

    pub(in crate::types) fn call_result(&self, ty: Type) -> TypedExpr {
        let main = self.declarations.binding("main");
        Self::expression(TypedExprKind::Leaf(TypedLeaf::Global(main, None)), ty)
    }

    pub(in crate::types) fn written_borrow(&self, ty: Type) -> TypedExpr {
        let borrowed = Box::new(self.local(ty.clone()));
        let kind = TypedExprKind::Borrow(ReferenceKind::Shared, borrowed);
        Self::expression(kind, Type::shared(ty))
    }

    pub(in crate::types) fn written_mut_borrow(&self, ty: Type) -> TypedExpr {
        let borrowed = Box::new(self.local(ty.clone()));
        let kind = TypedExprKind::Borrow(ReferenceKind::Mutable, borrowed);
        Self::expression(kind, Type::mutable(ty))
    }

    pub(in crate::types) fn string_views(&self) -> StringViews<'_> {
        let tables = Self::tables_of(&self.declarations, &self.collected);
        StringViews::new(
            &self.unifier,
            PlaceTypes::new(&self.unifier, tables.declared_types()),
        )
    }

    pub(in crate::types) fn argument(&self, value: TypedExpr) -> TypedArgument {
        TypedArgument {
            value,
            borrow: Borrow::None,
        }
    }

    pub(in crate::types) fn shared_group(&mut self, members: &[usize]) -> SharedGroup {
        let vars: Vec<_> = (0..=members.iter().copied().max().unwrap_or(0))
            .map(|_| self.fresh_var())
            .collect();
        let mut group = SharedGroup::new(vars[0]);
        for (position, member) in members.iter().enumerate() {
            group.add_position(vars[*member], position);
        }
        group
    }

    pub(in crate::types) fn shared_variable_group<'f>(
        &'f self,
        group: &'f SharedGroup,
    ) -> SharedVariableGroup<'f> {
        self.shared_variable_group_for(None, group)
    }

    fn shared_variable_group_for<'f>(
        &'f self,
        callee: Option<&'f TypedExpr>,
        group: &'f SharedGroup,
    ) -> SharedVariableGroup<'f> {
        let tables = Self::tables_of(&self.declarations, &self.collected);
        let call = SharedCall {
            group,
            callee: self.callee_borrows(callee),
        };
        SharedVariableGroup::new(call, tables, &self.unifier)
    }

    pub(in crate::types) fn shared_member_passing<'f>(
        &'f self,
        callee: Option<&'f TypedExpr>,
    ) -> SharedMemberPassing<'f> {
        let tables = Self::tables_of(&self.declarations, &self.collected);
        let places = PlaceTypes::new(&self.unifier, tables.declared_types());
        SharedMemberPassing::new(places, &self.unifier, self.callee_borrows(callee))
    }

    pub(in crate::types) fn callee_borrows<'f>(
        &'f self,
        callee: Option<&'f TypedExpr>,
    ) -> CalleeBorrows<'f> {
        CalleeBorrows::new(callee, &self.templates)
    }

    pub(in crate::types) fn shared_target(
        &mut self,
        referent: Type,
        depths: &[usize],
    ) -> ReferenceDepth {
        self.shared_target_at(None, referent, depths)
    }

    pub(in crate::types) fn shared_target_for(
        &mut self,
        callee: &TypedExpr,
        referent: Type,
        depths: &[usize],
    ) -> ReferenceDepth {
        self.shared_target_at(Some(callee), referent, depths)
    }

    pub(in crate::types) fn bounded_shared_target(
        &mut self,
        bound: Bound,
        referent: Type,
        depths: &[usize],
    ) -> ReferenceDepth {
        let group = self.shared_group(&vec![0; depths.len()]);
        self.unifier
            .variables()
            .state_mut(group.root())
            .bounds
            .add(bound);
        self.target_of_group(None, &group, referent, depths)
    }

    fn shared_target_at(
        &mut self,
        callee: Option<&TypedExpr>,
        referent: Type,
        depths: &[usize],
    ) -> ReferenceDepth {
        let group = self.shared_group(&vec![0; depths.len()]);
        self.target_of_group(callee, &group, referent, depths)
    }

    fn target_of_group(
        &self,
        callee: Option<&TypedExpr>,
        group: &SharedGroup,
        referent: Type,
        depths: &[usize],
    ) -> ReferenceDepth {
        let written: Vec<(Type, usize)> = (depths.iter())
            .map(|depth| (referent.clone(), *depth))
            .collect();
        let depths = Self::group_depths(&written);
        self.shared_variable_group_for(callee, group)
            .target_depth(&referent, &depths)
    }

    pub(in crate::types) fn group_depths(written: &[(Type, usize)]) -> GroupDepths {
        let arguments =
            (written.iter().enumerate()).map(|(position, (resolved, depth))| WrittenArgument {
                position,
                resolved: resolved.clone(),
                depth: *depth,
            });
        GroupDepths::new(arguments.collect())
    }

    pub(in crate::types) fn template_call(text: &str) -> TypedExpr {
        let template = RustTemplate {
            template: Rc::from(text),
            type_expr: TypeExpr::new(TypeExprKind::Hole, Self::span()),
            clauses: Vec::new(),
            lent: None,
            native: None,
            origin: TextOrigin::Written,
        };
        Self::expression(
            TypedExprKind::Leaf(TypedLeaf::Rust(Rc::new(template))),
            Type::Primitive(PrimitiveType::Bool),
        )
    }

    fn fresh_var(&mut self) -> crate::types::ty::TypeVar {
        let Type::Var(var) = self.unifier.variables().fresh() else {
            unreachable!("fresh makes a variable")
        };
        var
    }

    pub(in crate::types) fn int() -> Type {
        Type::Primitive(PrimitiveType::I64)
    }

    pub(in crate::types) fn string() -> Type {
        Type::Primitive(PrimitiveType::String)
    }

    pub(in crate::types) fn str() -> Type {
        Type::Primitive(PrimitiveType::Str)
    }

    pub(in crate::types) fn span() -> Span {
        Span::new(SourceId::new(0), 0..0)
    }

    fn expression(kind: TypedExprKind, ty: Type) -> TypedExpr {
        TypedExpr {
            kind,
            ty,
            span: Self::span(),
        }
    }

    fn split(&mut self) -> (PassingTables<'_>, &mut Unifier, &mut DeferredDecisions) {
        let tables = Self::tables_of(&self.declarations, &self.collected);
        (tables, &mut self.unifier, &mut self.deferred)
    }

    fn tables_of<'f>(
        declarations: &'f DeclarationsFixture,
        collected: &'f CollectedFacts,
    ) -> PassingTables<'f> {
        PassingTables {
            declarations: declarations.declarations(),
            bindings: declarations.program_bindings(),
            generics: declarations.generics(),
            collected,
            enclosing: None,
        }
    }
}
