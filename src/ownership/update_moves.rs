use std::rc::Rc;

use super::destroyed_holders::{DestroyedHolder, DestroyedHolders};
use super::destructor_rules::DestructorRules;
use super::map_field::MapField;
use super::update_bases::UpdateBases;
use super::update_fix::UpdateFix;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr, WrittenRoot};

pub struct UpdateMoves<'r, 'p> {
    rules: &'r DestructorRules<'p>,
}

pub struct UpdateMove<'p> {
    pub names: Vec<Rc<str>>,
    pub owner: BindingId,
    pub types: Vec<Type>,
    pub base: &'p TypedExpr,
    pub span: Span,
    pub fix: UpdateFix,
    pub map: Option<MapField>,
}

struct StructUpdate<'p> {
    expr: &'p TypedExpr,
    owner: BindingId,
    base: &'p TypedExpr,
    fields: &'p [(FieldLabel, TypedExpr)],
}

impl<'r, 'p> UpdateMoves<'r, 'p> {
    pub fn new(rules: &'r DestructorRules<'p>) -> Self {
        Self { rules }
    }

    pub fn of(&self, expr: &'p TypedExpr) -> Option<UpdateMove<'p>> {
        match &expr.kind {
            TypedExprKind::Struct(TypedStructExpr::Update(owner, base, fields)) => self
                .struct_update(&StructUpdate {
                    expr,
                    owner: *owner,
                    base,
                    fields,
                }),
            TypedExprKind::Assoc(base, ..) => self.updated_collection(expr, base),
            _ => None,
        }
    }

    fn struct_update(&self, update: &StructUpdate<'p>) -> Option<UpdateMove<'p>> {
        let bases = UpdateBases::new(
            self.rules.program.declarations.types().structs(),
            &self.rules.copy,
        );
        let (names, types): (Vec<_>, Vec<_>) = bases
            .unlisted_fields(update.expr, update.fields)
            .into_iter()
            .filter(|field| bases.moves(field))
            .unzip();
        if names.is_empty() {
            return None;
        }
        if !self.rules.destroyed.contains(&update.owner) {
            return self.updated_field(update.expr, update.base, types);
        }
        Some(UpdateMove {
            fix: self.carried_fix(update, &names, &types),
            map: None,
            names,
            owner: update.owner,
            types,
            base: update.base,
            span: update.expr.span,
        })
    }

    fn carried_fix(
        &self,
        update: &StructUpdate<'p>,
        names: &[Rc<str>],
        types: &[Type],
    ) -> UpdateFix {
        let lists_fields = (update.fields.iter()).all(|(_, value)| value.span != update.expr.span);
        let has_clones = types.iter().all(|ty| self.rules.clone.is_clone(ty));
        match self.written_place(update.expr, update.base) {
            Some(owner) if lists_fields && has_clones => UpdateFix::SetFields {
                fields: names.to_vec(),
                owner,
            },
            _ => UpdateFix::ChangeValueInPlace,
        }
    }

    fn updated_field(
        &self,
        expr: &TypedExpr,
        base: &'p TypedExpr,
        types: Vec<Type>,
    ) -> Option<UpdateMove<'p>> {
        let holder = self.innermost_holder(base)?;
        let fix = match self.written_place(expr, base) {
            Some(read) if self.rules.clone.is_clone(&base.ty) => UpdateFix::CloneField { read },
            Some(read) => UpdateFix::ChangeFieldInPlace { read },
            None => UpdateFix::ChangeValueInPlace,
        };
        Some(UpdateMove {
            names: vec![holder.label],
            owner: holder.owner,
            types,
            base,
            span: base.span,
            fix,
            map: None,
        })
    }

    fn innermost_holder(&self, base: &TypedExpr) -> Option<DestroyedHolder> {
        let declared = self.rules.program.declarations.types();
        DestroyedHolders::new(declared, self.rules.destroyed)
            .around_place(&base.field_place()?)?
            .pop()
    }

    fn updated_collection(&self, expr: &TypedExpr, base: &'p TypedExpr) -> Option<UpdateMove<'p>> {
        let moved = self.updated_field(expr, base, vec![base.ty.clone()])?;
        Some(UpdateMove {
            map: self.map_field(expr, base),
            ..moved
        })
    }

    fn map_field(&self, update: &TypedExpr, base: &TypedExpr) -> Option<MapField> {
        let Type::Named(map, _) = &base.ty else {
            return None;
        };
        let program = self.rules.program;
        (program.declarations.types().rust_types()).map_kind(*map)?;
        let place = base.field_place()?;
        let read = (self.written_place(update, base))
            .unwrap_or_else(|| WrittenRoot::named(MapField::BOUND_VALUE).with_fields(&place.path));
        Some(MapField {
            read,
            constructor: program.bindings.get(*map).name().into(),
        })
    }

    fn written_place(&self, update: &TypedExpr, base: &TypedExpr) -> Option<String> {
        let place = base.field_place()?;
        (Self::root_span(base) != update.span).then(|| place.written(&self.rules.program.bindings))
    }

    fn root_span(place: &TypedExpr) -> Span {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => Self::root_span(owner),
            _ => place.span,
        }
    }
}
