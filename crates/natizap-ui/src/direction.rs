//! Which way a paragraph of text runs, so text written right to left
//! (Arabic, Hebrew, Persian, Urdu…) can be laid against the right edge, as
//! the phone does.

/// Whether `paragraph` runs right to left: its first letter with a strong
/// direction belongs to a script written that way. Digits, punctuation and
/// emoji have no direction of their own, so "10 مرحبا" runs right to left
/// and "OK, مرحبا" left to right.
pub fn is_right_to_left(paragraph: &str) -> bool {
    paragraph
        .chars()
        .find(|c| is_rtl_letter(*c) || c.is_alphabetic())
        .is_some_and(is_rtl_letter)
}

/// Letters of the scripts written right to left: Hebrew, Arabic, Syriac,
/// Thaana, N'Ko, Samaritan, Mandaic, their presentation forms, and the
/// historic ones above the basic plane. Their digits run left to right.
fn is_rtl_letter(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{08FF}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFF}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}'
    ) && !c.is_numeric()
}

#[cfg(test)]
mod tests {
    use super::is_right_to_left;

    #[test]
    fn follows_the_first_letter_with_a_direction() {
        assert!(is_right_to_left("مرحبا، كيف حالك؟"));
        assert!(is_right_to_left("שלום"));
        assert!(is_right_to_left("اجتماع natizap يوم الأحد"));
        assert!(!is_right_to_left("Meeting at 3pm مع أحمد"));
        assert!(!is_right_to_left("Hello"));
    }

    #[test]
    fn skips_what_has_no_direction_of_its_own() {
        assert!(is_right_to_left("10:30 — مرحبا"));
        assert!(is_right_to_left("😀 «مرحبا»"));
        assert!(is_right_to_left("٣ رسائل"));
        assert!(!is_right_to_left("٣٤٥"));
        assert!(!is_right_to_left(""));
    }
}
