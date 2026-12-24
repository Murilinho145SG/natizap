//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("No communities yet", "Nenhuma comunidade ainda"),
    (
        "Communities you join on your phone show up here.",
        "As comunidades em que você entra pelo celular aparecem aqui.",
    ),
    ("Communities", "Comunidades"),
    ("Announcements", "Avisos"),
    ("{count} members", "{count} membros"),
    ("Join", "Entrar"),
    ("Joining…", "Entrando…"),
    (
        "Pick a group to open its chat",
        "Escolha um grupo para abrir a conversa",
    ),
    // Making a group.
    ("New group", "Novo grupo"),
    ("Group name", "Nome do grupo"),
    ("{count} people chosen", "{count} pessoas escolhidas"),
    ("Cancel", "Cancelar"),
    ("Create", "Criar"),
    ("Creating…", "Criando…"),
    ("Choose", "Escolher"),
    (
        "Could not make the group: {error}",
        "Não foi possível criar o grupo: {error}",
    ),
    (
        "That file is not a photo natizap can read",
        "Esse arquivo não é uma foto que o natizap consiga ler",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
