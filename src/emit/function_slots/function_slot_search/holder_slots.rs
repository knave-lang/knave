use super::part_slots::PartSlots;
use super::slot_search::SlotSearch;
use crate::core::FieldLabel;
use crate::emit::function_slots::declared_slots::DeclaredSlots;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_view::SlotView;
use crate::types::{
    AccessPath, AccessStep, DeclaredHolders, Type, TypedExpr, TypedExprKind, TypedStructExpr,
};

pub(super) struct HolderSlots<'s, 'a, S> {
    search: &'s mut S,
    holders: DeclaredHolders<'a>,
}

impl<'s, 'a, S: SlotSearch<'a>> HolderSlots<'s, 'a, S> {
    pub(super) fn new(search: &'s mut S) -> Self {
        let program = search.callees().program();
        let holders = DeclaredHolders::new(program.declarations.types(), &program.bindings);
        Self { search, holders }
    }

    pub(super) fn built(&mut self, expr: &TypedExpr, reach: TypeReach) -> Option<Type> {
        (self.variant(expr, reach)).or_else(|| self.struct_or_change(expr, reach))
    }

    fn variant(&mut self, expr: &TypedExpr, reach: TypeReach) -> Option<Type> {
        let TypedExprKind::Variant(variant, payloads, order) = &expr.kind else {
            return None;
        };
        let holder = self.search.shapes().open(&expr.ty);
        let declared =
            DeclaredSlots::new(self.search.shapes()).of(self.holders.payloads(*variant), &holder);
        let written: Vec<(&TypedExpr, Type)> = (payloads.iter().enumerate())
            .filter_map(|(position, payload)| {
                let declared = declared.get(order.field_of(position))?;
                Some((payload, self.passed_as(payload, declared)))
            })
            .collect();
        PartSlots::of_arguments(self.search, &holder).all(written, reach);
        Some(holder)
    }

    fn passed_as(&self, payload: &TypedExpr, declared: &Type) -> Type {
        if self.holders.adds_box(declared, &payload.ty) {
            SlotView::element(declared, 1)
        } else {
            declared.clone()
        }
    }

    fn struct_or_change(&mut self, expr: &TypedExpr, reach: TypeReach) -> Option<Type> {
        match &expr.kind {
            TypedExprKind::Struct(built) => Some(self.structure(built, expr, reach)),
            TypedExprKind::Assoc(base, path, item) => {
                let base = self.search.expr(base, TypeReach::Open);
                self.put(&base, &path.map_keys(|key| key), item);
                Some(base)
            }
            TypedExprKind::Assign(assignment) => {
                let [place, .., item] = assignment.arguments.as_slice() else {
                    return None;
                };
                let place = self.search.expr(&place.value, TypeReach::Open);
                let path = assignment.keyed_path().map_keys(|key| &key.value);
                self.put(&place, &path, &item.value);
                Some(expr.ty.clone())
            }
            _ => None,
        }
    }

    fn structure(&mut self, built: &TypedStructExpr, expr: &TypedExpr, reach: TypeReach) -> Type {
        match built {
            TypedStructExpr::New(_, fields) => self.new_struct(fields, expr, reach),
            TypedStructExpr::Update(_, base, fields) => {
                let holder = self.new_struct(fields, expr, TypeReach::Open);
                let base = self.search.expr(base, TypeReach::Open);
                self.search.flows().equate(&base, &holder);
                holder
            }
            TypedStructExpr::Field(owner, label) => self.field(owner, label, expr),
        }
    }

    fn new_struct(
        &mut self,
        fields: &[(FieldLabel, TypedExpr)],
        expr: &TypedExpr,
        reach: TypeReach,
    ) -> Type {
        let holder = self.search.shapes().open(&expr.ty);
        let fields: Vec<(&TypedExpr, Type)> = (fields.iter())
            .filter_map(|(label, field)| Some((field, self.field_of(label, &holder)?)))
            .collect();
        PartSlots::new(self.search).all(fields, reach);
        holder
    }

    fn field(&mut self, owner: &TypedExpr, label: &FieldLabel, expr: &TypedExpr) -> Type {
        let owner = self.search.expr(owner, TypeReach::Open);
        let field =
            (self.field_of(label, &owner)).unwrap_or_else(|| self.search.shapes().open(&expr.ty));
        self.search.shapes().value(field, expr)
    }

    fn field_of(&mut self, label: &FieldLabel, holder: &Type) -> Option<Type> {
        let Type::Named(owner, _) = holder.referent() else {
            return None;
        };
        let declared = self.holders.field(*owner, label);
        DeclaredSlots::new(self.search.shapes())
            .of(declared, holder)
            .pop()
    }

    fn put(&mut self, holder: &Type, path: &AccessPath<&TypedExpr>, item: &TypedExpr) {
        let part = (path.steps().iter()).fold(SlotView::element(holder, 0), |part, step| {
            self.part_at(&part, step).unwrap_or(part)
        });
        PartSlots::new(self.search).one(item, &part, TypeReach::Open);
    }

    fn part_at(&mut self, holder: &Type, step: &AccessStep<&TypedExpr>) -> Option<Type> {
        match step {
            AccessStep::Field(_, label) => self.field_of(label, holder),
            AccessStep::Index(key) | AccessStep::MapKey(key) => {
                self.search.expr(key, TypeReach::Open);
                Some(SlotView::element(holder, 1))
            }
        }
    }
}
