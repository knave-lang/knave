use super::closures_called_once::ClosuresCalledOnce;
use super::copied_closures::CopiedClosures;
use super::hiding_locals::HidingLocals;

pub struct ClosureLocals<'w> {
    pub hiding: HidingLocals<'w>,
    pub copied: CopiedClosures<'w>,
    pub called_once: ClosuresCalledOnce,
}
