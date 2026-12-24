//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Nothing planned", "Nada marcado"),
    ("Calendar", "Agenda"),
    (
        "Add an event: “Dentist Friday 2pm”",
        "Novo evento: “Dentista sexta 14h”",
    ),
    (
        "{title} · {when} · Enter to add",
        "{title} · {when} · Enter para adicionar",
    ),
    (
        "Say when: a day or a time",
        "Diga quando: um dia ou um horário",
    ),
    ("Agreed in {chat}", "Combinado em {chat}"),
    ("{when} · with {people}", "{when} · com {people}"),
    ("{some} and {last}", "{some} e {last}"),
    ("Add to calendar", "Adicionar à agenda"),
    ("Dismiss", "Dispensar"),
    ("All day", "Dia todo"),
    ("Remove", "Remover"),
    (
        "Plans agreed in your chats show up here to add.",
        "Planos combinados nas suas conversas aparecem aqui para adicionar.",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
