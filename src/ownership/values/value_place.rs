use super::value_site::ValueSite;

#[derive(Clone)]
pub(super) struct ValuePlace {
    site: ValueSite,
    keeps_the_function: bool,
}

impl ValuePlace {
    pub(super) fn keeping(site: ValueSite) -> Self {
        Self {
            site,
            keeps_the_function: true,
        }
    }

    pub(super) fn unsure(site: ValueSite) -> Self {
        Self {
            site,
            keeps_the_function: false,
        }
    }

    pub(super) fn keeps_the_function(&self) -> bool {
        self.keeps_the_function
    }

    pub(super) fn into_site(self) -> ValueSite {
        self.site
    }
}
