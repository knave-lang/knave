#[inline]
#[track_caller]
pub fn convert<To: Integer, From: Integer>(value: From, shown_target: &str) -> To {
    let signed = From::try_from(-1_i128).is_ok();
    let converted = if signed {
        TryInto::<i128>::try_into(value)
            .ok()
            .and_then(|wide| To::try_from(wide).ok())
    } else {
        TryInto::<u128>::try_into(value)
            .ok()
            .and_then(|wide| To::try_from(wide).ok())
    };
    match converted {
        Some(converted) => converted,
        None => conversion_overflow(value, shown_target),
    }
}

#[cold]
#[inline(never)]
#[track_caller]
fn conversion_overflow<From: Integer>(value: From, shown_target: &str) -> ! {
    panic!("attempt to convert {value} to `{shown_target}` with overflow")
}
