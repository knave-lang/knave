use super::known_closure::KnownClosure;

pub enum CalledClosures<'w> {
    Function,
    Unknown,
    PastTheLimit,
    Known(Vec<KnownClosure<'w>>),
}
