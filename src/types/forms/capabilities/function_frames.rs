use crate::types::function_frame::FunctionFrame;

pub(in crate::types) trait FunctionFrames {
    fn within_frame<T>(&mut self, frame: FunctionFrame, body: impl FnOnce(&mut Self) -> T) -> T;
    fn is_inside_function(&self) -> bool;
}
