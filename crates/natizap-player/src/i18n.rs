//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    (
        "Could not play this file: {error}",
        "Não foi possível reproduzir este arquivo: {error}",
    ),
    ("Loading…", "Carregando…"),
    ("Mute (M)", "Silenciar (M)"),
    ("Pause (Space)", "Pausar (Espaço)"),
    ("Play (Space)", "Reproduzir (Espaço)"),
    ("Unmute (M)", "Ativar o som (M)"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
