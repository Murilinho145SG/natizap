//! The interface's language: every crate's catalog, installed at startup
//! and again whenever the user picks another language.

use gpui::{App, Entity};
use natizap_themes::{LanguageChosen, ThemeBook};
use natizap_ui::{Catalog, set_language};

/// Every crate's translations.
const CATALOGS: &[Catalog] = &[natizap_ui::i18n::PT_BR, natizap_themes::PT_BR];

/// Speaks the language `themes` keeps, and follows the user's choice.
pub(crate) fn follow(themes: &Entity<ThemeBook>, cx: &mut App) {
    let language = themes.read(cx).language();
    set_language(language, CATALOGS, cx);
    cx.subscribe(themes, |_, LanguageChosen(language), cx| {
        set_language(*language, CATALOGS, cx);
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn a_text_reads_the_same_in_every_crate() {
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for (english, translated) in CATALOGS.iter().flat_map(|catalog| catalog.iter()) {
            if let Some(before) = seen.insert(english, translated) {
                assert_eq!(before, *translated, "{english:?} is translated two ways");
            }
        }
    }
}
