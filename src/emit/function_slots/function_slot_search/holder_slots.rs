use super::part_slots::PartSlots;
use super::slot_search::SlotSearch;
use crate::core::FieldLabel;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_view::SlotView;
use crate::types::{DeclaredHolders, Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub(super) struct HolderSlots<'s, 'a, S> {
    search: &'s mut S,
    holders: DeclaredHolders<'a>,
}

impl<'s, 'a, S: SlotSearch<'a>> HolderSlots<'s, 'a, S> {
    pub(super) fn new(search: &'s mut S) -> Self {
        let holders = search.callees().holders();
        Self { search, holders }
    }

    pub(super) fn built(&mut self, expr: &TypedExpr, reach: TypeReach) -> Option<Type> {
        match &expr.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                let holder = self.search.shapes().open(&expr.ty);
                let declared =
                    (self.holders.payloads(*variant)).map(|declared| declared.of_holder(&holder));
                let payloads = order.in_field_order(payloads).into_iter();
                PartSlots::new(self.search)
                    .all(payloads.zip(declared.into_iter().flatten()), reach);
                Some(holder)
            }
            TypedExprKind::Struct(built) => Some(self.structure(built, expr, reach)),
            TypedExprKind::Assoc(base, keys, item) => {
                let base = self.search.expr(base, TypeReach::Open);
                self.put(&base, keys.iter(), item);
                Some(base)
            }
            TypedExprKind::Assign(assignment) => {
                let [place, keys @ .., item] = assignment.arguments.as_slice() else {
                    return None;
                };
                let place = self.search.expr(&place.value, TypeReach::Open);
                self.put(&place, keys.iter().map(|key| &key.value), &item.value);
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

    fn field_of(&self, label: &FieldLabel, holder: &Type) -> Option<Type> {
        let Type::Named(owner, _) = holder.referent() else {
            return None;
        };
        (self.holders.field(*owner, label)?.of_holder(holder)).pop()
    }

    fn put<'e>(
        &mut self,
        holder: &Type,
        keys: impl ExactSizeIterator<Item = &'e TypedExpr>,
        item: &TypedExpr,
    ) {
        let element = SlotView::element(holder, keys.len());
        for key in keys {
            self.search.expr(key, TypeReach::Open);
        }
        PartSlots::new(self.search).one(item, &element, TypeReach::Open);
    }
}
