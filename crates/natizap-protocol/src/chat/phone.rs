//! Phone numbers written the way their country writes them. libphonenumber
//! knows every country's every rule, and its Rust port kept 15 MB or more
//! of metadata and compiled patterns for it; natizap only shows numbers, so
//! it keeps the country codes, the formats of the countries most people
//! write to, and groups the rest's digits evenly.

/// The country calling codes in use. No code begins another, so a number
/// starts with exactly one of them.
const COUNTRY_CODES: &[u16] = &[
    1, 7, 20, 27, 30, 31, 32, 33, 34, 36, 39, 40, 41, 43, 44, 45, 46, 47, 48, 49, 51, 52, 53, 54,
    55, 56, 57, 58, 60, 61, 62, 63, 64, 65, 66, 81, 82, 84, 86, 90, 91, 92, 93, 94, 95, 98, 211,
    212, 213, 216, 218, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 230, 231, 232, 233, 234,
    235, 236, 237, 238, 239, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 252, 253,
    254, 255, 256, 257, 258, 260, 261, 262, 263, 264, 265, 266, 267, 268, 269, 290, 291, 297, 298,
    299, 350, 351, 352, 353, 354, 355, 356, 357, 358, 359, 370, 371, 372, 373, 374, 375, 376, 377,
    378, 380, 381, 382, 383, 385, 386, 387, 389, 420, 421, 423, 500, 501, 502, 503, 504, 505, 506,
    507, 508, 509, 590, 591, 592, 593, 594, 595, 596, 597, 598, 599, 670, 672, 673, 674, 675, 676,
    677, 678, 679, 680, 681, 682, 683, 685, 686, 687, 688, 689, 690, 691, 692, 800, 808, 850, 852,
    853, 855, 856, 870, 878, 880, 881, 882, 883, 886, 888, 960, 961, 962, 963, 964, 965, 966, 967,
    968, 970, 971, 972, 973, 974, 975, 976, 977, 979, 992, 993, 994, 995, 996, 998,
];

/// How a country writes its numbers: for numbers after `code` starting with
/// `prefix`, each `#` of `pattern` is a digit, and its length in digits is
/// the number's. The first that fits is used.
struct Format {
    code: u16,
    prefix: &'static str,
    pattern: &'static str,
}

const FORMATS: &[Format] = &[
    // The United States, Canada and the rest of the North American plan.
    Format {
        code: 1,
        prefix: "",
        pattern: "###-###-####",
    },
    // Brazil: mobiles, and landlines and mobiles from before the extra 9,
    // which WhatsApp still keeps many in.
    Format {
        code: 55,
        prefix: "",
        pattern: "## #####-####",
    },
    Format {
        code: 55,
        prefix: "",
        pattern: "## ####-####",
    },
    Format {
        code: 351,
        prefix: "",
        pattern: "### ### ###",
    },
    Format {
        code: 34,
        prefix: "",
        pattern: "### ## ## ##",
    },
    Format {
        code: 33,
        prefix: "",
        pattern: "# ## ## ## ##",
    },
    Format {
        code: 39,
        prefix: "3",
        pattern: "### ### ####",
    },
    Format {
        code: 44,
        prefix: "7",
        pattern: "#### ######",
    },
    Format {
        code: 49,
        prefix: "1",
        pattern: "#### #######",
    },
    Format {
        code: 49,
        prefix: "1",
        pattern: "### #######",
    },
    Format {
        code: 54,
        prefix: "911",
        pattern: "# ## ####-####",
    },
    Format {
        code: 52,
        prefix: "",
        pattern: "## #### ####",
    },
    Format {
        code: 598,
        prefix: "9",
        pattern: "# ### ## ##",
    },
    Format {
        code: 595,
        prefix: "9",
        pattern: "### ### ###",
    },
    Format {
        code: 56,
        prefix: "9",
        pattern: "# #### ####",
    },
];

/// The fewest and most digits a number has after its country code.
const NATIONAL: std::ops::RangeInclusive<usize> = 4..=14;

/// `digits`, a number in international form without its `+`, as its
/// country writes it (`+55 11 98765-4321`); `None` when it is no number:
/// no country has its code, it is too short or long, or it fits none of
/// its country's formats here.
pub(super) fn format(digits: &str) -> Option<String> {
    if !digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let (code, national) = (1..=3).find_map(|length| {
        let code = digits.get(..length)?.parse::<u16>().ok()?;
        COUNTRY_CODES
            .contains(&code)
            .then(|| (code, &digits[length..]))
    })?;
    if !NATIONAL.contains(&national.len()) {
        return None;
    }
    let mut formats = FORMATS
        .iter()
        .filter(|format| format.code == code)
        .peekable();
    let written = if formats.peek().is_none() {
        grouped(national)
    } else {
        // Fitting none of its country's formats, it is no number there.
        let format = formats.find(|format| {
            national.starts_with(format.prefix)
                && format.pattern.bytes().filter(|&byte| byte == b'#').count() == national.len()
        })?;
        fill(format.pattern, national)
    };
    Some(format!("+{code} {written}"))
}

/// `digits` in `pattern`, a digit for each `#`.
fn fill(pattern: &str, digits: &str) -> String {
    let mut digits = digits.chars();
    pattern
        .chars()
        .map(|place| match place {
            '#' => digits.next().unwrap_or_default(),
            other => other,
        })
        .collect()
}

/// `digits` in groups of three, the last two groups of four when three do
/// not divide them, as most countries without a format here write them.
fn grouped(digits: &str) -> String {
    if digits.len() < 8 {
        let (first, last) = digits.split_at(digits.len() / 2);
        return format!("{first} {last}");
    }
    let fours = match digits.len() % 3 {
        0 => 0,
        1 => 1,
        _ => 2,
    };
    let threes = (digits.len() - 4 * fours) / 3;
    let mut groups = Vec::with_capacity(threes + fours);
    let mut rest = digits;
    for length in std::iter::repeat_n(3, threes).chain(std::iter::repeat_n(4, fours)) {
        let (group, after) = rest.split_at(length);
        groups.push(group);
        rest = after;
    }
    groups.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_country_its_own_way() {
        for (digits, written) in [
            ("5511987654321", "+55 11 98765-4321"),
            ("554133221100", "+55 41 3322-1100"),
            ("554199000198", "+55 41 9900-0198"),
            ("14155552671", "+1 415-555-2671"),
            ("351912345678", "+351 912 345 678"),
            ("447911123456", "+44 7911 123456"),
            ("5491123456789", "+54 9 11 2345-6789"),
            ("33612345678", "+33 6 12 34 56 78"),
        ] {
            assert_eq!(format(digits).as_deref(), Some(written), "{digits}");
        }
    }

    #[test]
    fn groups_the_digits_of_countries_without_a_format() {
        assert_eq!(
            format("8613812345678").as_deref(),
            Some("+86 138 1234 5678")
        );
        assert_eq!(format("27821234567").as_deref(), Some("+27 821 234 567"));
        assert_eq!(
            format("2348031234567").as_deref(),
            Some("+234 803 123 4567")
        );
        assert_eq!(format("3725123456").as_deref(), Some("+372 512 3456"));
        assert_eq!(format("68112345").as_deref(), Some("+681 12 345"));
    }

    #[test]
    fn what_is_no_number_is_not_written_as_one() {
        assert_eq!(format("5511"), None);
        assert_eq!(format("5511999"), None);
        assert_eq!(format("999123456789"), None);
        assert_eq!(format("55119876543210000"), None);
        assert_eq!(format("55abc"), None);
    }
}
