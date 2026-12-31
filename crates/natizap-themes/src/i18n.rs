//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Language", "Idioma"),
    ("Theme", "Tema"),
    ("Follow the system", "Seguir o sistema"),
    (
        "One theme while the system is light, another while it is dark",
        "Um tema enquanto o sistema está claro, outro enquanto está escuro",
    ),
    ("While it is light", "Enquanto está claro"),
    ("While it is dark", "Enquanto está escuro"),
    ("Shape and motion", "Forma e movimento"),
    ("Corners", "Cantos"),
    (
        "How round bubbles and buttons are",
        "Quanto balões e botões são redondos",
    ),
    ("Round", "Redondo"),
    ("Soft", "Suave"),
    ("Square", "Quadrado"),
    ("Glass thickness", "Espessura do vidro"),
    (
        "How much of what passes under it shows",
        "Quanto do que passa por baixo aparece",
    ),
    ("Thin", "Fino"),
    ("Regular", "Regular"),
    ("Thick", "Espesso"),
    ("Reduce transparency", "Reduzir transparência"),
    (
        "Opaque surfaces, nothing showing under them",
        "Superfícies opacas, sem nada por baixo",
    ),
    ("Reduce motion", "Reduzir movimento"),
    (
        "Things change at once, without springs or slides",
        "Troca direta, sem molas nem deslizes",
    ),
    ("Customize", "Personalizar"),
    ("Delete theme", "Apagar tema"),
    ("Name", "Nome"),
    ("Delete", "Apagar"),
    ("Cancel", "Cancelar"),
    ("Save", "Salvar"),
    ("Surfaces", "Superfícies"),
    ("Window edge", "Borda da janela"),
    ("Chat list", "Lista de conversas"),
    ("Conversation", "Conversa"),
    ("Raised", "Elevado"),
    ("Lines", "Linhas"),
    ("Text", "Texto"),
    ("Secondary text", "Texto secundário"),
    ("Links", "Links"),
    ("Accent", "Destaque"),
    ("On the accent", "Sobre o destaque"),
    ("Selection", "Seleção"),
    ("Messages", "Mensagens"),
    ("Sent messages", "Mensagens enviadas"),
    ("Received messages", "Mensagens recebidas"),
    ("States", "Estados"),
    ("Healthy", "Saudável"),
    ("Attention", "Atenção"),
    ("Glass", "Vidro"),
    ("Rim", "Contorno"),
    ("Hover", "Ao passar o mouse"),
    ("Scrim", "Véu"),
    ("Scrollbar", "Barra de rolagem"),
    ("Scrollbar, held", "Barra de rolagem, segurada"),
    ("Code", "Código"),
    ("Keywords", "Palavras-chave"),
    ("Strings", "Textos"),
    ("Numbers", "Números"),
    ("Types", "Tipos"),
    ("Calls", "Chamadas"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
