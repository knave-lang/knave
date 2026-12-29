use rustc_hash::FxHashMap;

use crate::core::{BindingId, ModuleId};
use crate::emit::plan::item_info::ItemInfo;

pub struct NameClaims<'p> {
    rust_types: FxHashMap<&'p str, BindingId>,
    holders: FxHashMap<(ModuleId, String), BindingId>,
    items: FxHashMap<BindingId, ItemInfo>,
}

impl<'p> NameClaims<'p> {
    const FIRST_RENAME_SUFFIX: usize = 2;

    pub fn beside(rust_types: impl Iterator<Item = (&'p str, BindingId)>) -> Self {
        let mut first_of_each_name = FxHashMap::default();
        for (name, binding) in rust_types {
            first_of_each_name.entry(name).or_insert(binding);
        }
        Self {
            rust_types: first_of_each_name,
            holders: FxHashMap::default(),
            items: FxHashMap::default(),
        }
    }

    pub fn holder(&self, item: &ItemInfo) -> Option<BindingId> {
        let holder = self.holders.get(&(item.module, item.name.clone()));
        holder.or_else(|| self.shadowed_rust_type(item)).copied()
    }

    fn shadowed_rust_type(&self, item: &ItemInfo) -> Option<&BindingId> {
        (self.rust_types.get(item.name.as_str())).filter(|_| item.kind.is_type())
    }

    pub fn claim(&mut self, binding: BindingId, item: ItemInfo) {
        self.holders
            .insert((item.module, item.name.clone()), binding);
        self.items.insert(binding, item);
    }

    pub fn claim_renamed(&mut self, binding: BindingId, item: ItemInfo) {
        let name = self.next_free_name(&item);
        self.claim(binding, ItemInfo { name, ..item });
    }

    fn next_free_name(&self, item: &ItemInfo) -> String {
        let separator = if item.kind.is_type() { "" } else { "_" };
        (Self::FIRST_RENAME_SUFFIX..)
            .map(|suffix| format!("{}{separator}{suffix}", item.name))
            .find(|candidate| !self.holders.contains_key(&(item.module, candidate.clone())))
            .expect("an unbounded range holds a free name")
    }

    pub fn into_items(self) -> FxHashMap<BindingId, ItemInfo> {
        self.items
    }
}

#[cfg(test)]
mod tests {
    use super::NameClaims;
    use crate::core::{BindingId, ModuleId};
    use crate::emit::plan::item_info::ItemInfo;
    use crate::emit::plan::item_kind::ItemKind;
    use crate::emit::visibility::Visibility;

    struct ClaimsFixture;

    impl ClaimsFixture {
        const RUST_TYPE: BindingId = BindingId::from_index(0);
        const LATER_RUST_TYPE: BindingId = BindingId::from_index(1);
        const FIRST: BindingId = BindingId::from_index(2);
        const SECOND: BindingId = BindingId::from_index(3);
        const THIRD: BindingId = BindingId::from_index(4);

        fn beside_two_rust_types_named_vec() -> NameClaims<'static> {
            NameClaims::beside(
                [("Vec", Self::RUST_TYPE), ("Vec", Self::LATER_RUST_TYPE)].into_iter(),
            )
        }

        fn item(name: &str, kind: ItemKind) -> ItemInfo {
            Self::item_in(ModuleId::new(0), name, kind)
        }

        fn item_in(module: ModuleId, name: &str, kind: ItemKind) -> ItemInfo {
            ItemInfo {
                module,
                name: name.to_string(),
                kind,
                visibility: Visibility::Private,
            }
        }

        fn third_name_for(name: &str, kind: ItemKind) -> String {
            let mut claims = NameClaims::beside(std::iter::empty());
            claims.claim(Self::FIRST, Self::item(name, kind));
            claims.claim_renamed(Self::SECOND, Self::item(name, kind));
            claims.claim_renamed(Self::THIRD, Self::item(name, kind));
            claims.into_items()[&Self::THIRD].name.clone()
        }
    }

    #[test]
    fn a_claimed_name_has_its_claimer_as_holder() {
        let mut claims = ClaimsFixture::beside_two_rust_types_named_vec();
        let area = ClaimsFixture::item("area", ItemKind::Function);
        assert_eq!(claims.holder(&area), None);
        claims.claim(
            ClaimsFixture::FIRST,
            ClaimsFixture::item("area", ItemKind::Function),
        );
        assert_eq!(claims.holder(&area), Some(ClaimsFixture::FIRST));
    }

    #[test]
    fn a_name_claimed_in_one_module_is_free_in_another() {
        let mut claims = ClaimsFixture::beside_two_rust_types_named_vec();
        claims.claim(
            ClaimsFixture::FIRST,
            ClaimsFixture::item("area", ItemKind::Function),
        );
        let elsewhere = ClaimsFixture::item_in(ModuleId::new(1), "area", ItemKind::Function);
        assert_eq!(claims.holder(&elsewhere), None);
    }

    #[test]
    fn the_first_rust_type_of_a_name_holds_it_against_a_type() {
        let claims = ClaimsFixture::beside_two_rust_types_named_vec();
        let vec = ClaimsFixture::item("Vec", ItemKind::Struct);
        assert_eq!(claims.holder(&vec), Some(ClaimsFixture::RUST_TYPE));
    }

    #[test]
    fn a_rust_type_holds_no_name_against_a_constant() {
        let claims = ClaimsFixture::beside_two_rust_types_named_vec();
        let constant = ClaimsFixture::item("Vec", ItemKind::Const);
        assert_eq!(claims.holder(&constant), None);
    }

    #[test]
    fn a_renamed_function_takes_the_next_free_number_after_an_underscore() {
        let name = ClaimsFixture::third_name_for("area", ItemKind::Function);
        assert_eq!(name, "area_3");
    }

    #[test]
    fn a_renamed_type_takes_the_next_free_number_alone() {
        let name = ClaimsFixture::third_name_for("Shape", ItemKind::Struct);
        assert_eq!(name, "Shape3");
    }
}
