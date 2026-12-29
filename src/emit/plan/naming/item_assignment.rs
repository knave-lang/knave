use super::item_descriptions::ItemDescriptions;
use super::item_order::ItemOrder;
use super::name_claims::NameClaims;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::emit::entry_point::EntryPoint;
use crate::emit::plan::item_info::ItemInfo;
use crate::emit::plan::item_kind::ItemKind;
use crate::emit::plan::planned_items::PlannedItems;
use crate::emit::problems::EmitProblems;
use crate::types::{ProgramReach, TypedProgram};

pub struct ItemAssignment<'d> {
    program: &'d TypedProgram,
    entry: &'d EntryPoint,
    descriptions: &'d ItemDescriptions<'d>,
}

impl<'d> ItemAssignment<'d> {
    pub fn new(
        program: &'d TypedProgram,
        entry: &'d EntryPoint,
        descriptions: &'d ItemDescriptions<'d>,
    ) -> Self {
        Self {
            program,
            entry,
            descriptions,
        }
    }

    pub fn items(&self, reach: &ProgramReach) -> Result<PlannedItems, Diagnostics> {
        let mut claims = self.claims_beside_rust_types(reach);
        let mut diagnostics = Diagnostics::default();
        for binding in ItemOrder::new(self.program, self.entry).of(&reach.reached) {
            let item = self.item(binding);
            match claims.holder(&item) {
                None => claims.claim(binding, item),
                Some(holder) if self.yields_name(binding, holder) => {
                    claims.claim_renamed(binding, item);
                }
                Some(holder) => diagnostics.push(self.collision(&item.name, holder, binding)),
            }
        }
        let copies = self.program.ownership.field_copies.placed();
        diagnostics.into_result(PlannedItems::new(claims.into_items(), copies))
    }

    fn claims_beside_rust_types(&self, reach: &ProgramReach) -> NameClaims<'d> {
        let rust_types = self.program.declarations.types().rust_types();
        NameClaims::beside((reach.used_rust_types.iter()).filter_map(|binding| {
            let rust_type = rust_types.get(*binding)?;
            Some((rust_type.leading_name(), *binding))
        }))
    }

    fn item(&self, binding: BindingId) -> ItemInfo {
        let described = self.descriptions.describe(binding);
        if self.entry.is(binding) && described.kind == ItemKind::Function {
            let name = self.entry.rust_name().to_string();
            ItemInfo { name, ..described }
        } else {
            described
        }
    }

    fn yields_name(&self, binding: BindingId, holder: BindingId) -> bool {
        self.entry.is(holder) || self.program.bindings.origins().of(binding).is_introduced()
    }

    fn collision(&self, rust_name: &str, first: BindingId, second: BindingId) -> Diagnostic {
        let first_info = self.program.bindings.get(first);
        let second_info = self.program.bindings.get(second);
        let span = second_info
            .span()
            .or(first_info.span())
            .expect("user definitions have spans");
        EmitProblems::name_collision(
            rust_name,
            first_info.name(),
            second_info.name(),
            span,
            first_info.span(),
        )
    }
}
