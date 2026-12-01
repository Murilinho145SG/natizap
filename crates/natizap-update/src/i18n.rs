//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    (
        "natizap {version} is ready",
        "natizap {version} está pronto",
    ),
    ("Restart", "Reiniciar"),
    ("Installing the update…", "Instalando a atualização…"),
    ("natizap {version} is out", "natizap {version} disponível"),
    ("Download", "Baixar"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
