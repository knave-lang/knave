use knave_expand::mangle::NameMangler;

pub struct ChangingFieldTrait;

impl ChangingFieldTrait {
    pub fn path_beside(field_trait: &str) -> String {
        format!("{field_trait}Mut")
    }

    pub fn getter_of(field: &str) -> String {
        NameMangler::value(&format!("{field}-mut"))
    }
}
