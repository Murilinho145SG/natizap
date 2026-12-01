//! The two lines of your profile you can write: their limits, as the
//! phone sets them.

use natizap_ui::fill;

/// A line of your profile that can be edited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    About,
}

impl Field {
    /// What the row is called.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::About => "About",
        }
    }

    /// The most characters it may hold, as the phone allows.
    fn limit(self) -> usize {
        match self {
            Self::Name => 25,
            Self::About => 139,
        }
    }

    /// `text`, trimmed, if it may be saved as this field.
    ///
    /// # Errors
    ///
    /// Says why not, in the language `tr` reads: it is empty, or longer
    /// than the phone allows.
    pub(crate) fn check(
        self,
        text: &str,
        tr: &dyn Fn(&'static str) -> &'static str,
    ) -> Result<String, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err(fill(
                tr("{field} can't be empty"),
                &[("field", tr(self.label()))],
            ));
        }
        let count = text.chars().count();
        if count > self.limit() {
            return Err(fill(
                tr("{field} can be at most {limit} characters ({count} now)"),
                &[
                    ("field", tr(self.label())),
                    ("limit", &self.limit().to_string()),
                    ("count", &count.to_string()),
                ],
            ));
        }
        Ok(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::Field;

    /// Reads text in English, as the code writes it.
    fn english(text: &'static str) -> &'static str {
        text
    }

    #[test]
    fn trims_what_is_saved() {
        assert_eq!(
            Field::Name.check("  Dani  ", &english),
            Ok("Dani".to_owned())
        );
    }

    #[test]
    fn refuses_an_empty_line() {
        assert!(Field::Name.check("   ", &english).is_err());
        assert!(Field::About.check("", &english).is_err());
    }

    #[test]
    fn counts_characters_not_bytes() {
        let name = "é".repeat(25);
        assert!(Field::Name.check(&name, &english).is_ok());
        assert!(Field::Name.check(&format!("{name}é"), &english).is_err());
        assert!(Field::About.check(&"a".repeat(139), &english).is_ok());
        assert!(Field::About.check(&"a".repeat(140), &english).is_err());
    }
}
