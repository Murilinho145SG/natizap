//! How long a call lasted, in the words every place that shows one uses.

/// `seconds` as the phone says a call's length: `31 s`, `4 min`,
/// `1 h 5 min`.
#[must_use]
pub fn call_length(seconds: u32) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => match (seconds / 3600, seconds % 3600 / 60) {
            (hours, 0) => format!("{hours} h"),
            (hours, minutes) => format!("{hours} h {minutes} min"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::call_length;

    #[test]
    fn a_length_reads_as_the_phone_says_it() {
        assert_eq!(call_length(59), "59 s");
        assert_eq!(call_length(240), "4 min");
        assert_eq!(call_length(3900), "1 h 5 min");
        assert_eq!(call_length(7200), "2 h");
    }
}
