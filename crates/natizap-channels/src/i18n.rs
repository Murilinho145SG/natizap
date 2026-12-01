//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Channels", "Canais"),
    (
        "Follow a channel: paste its link",
        "Seguir um canal: cole o link",
    ),
    (
        "That is not a channel link.",
        "Isso não é um link de canal.",
    ),
    (
        "No channel could be followed with that link.",
        "Não foi possível seguir um canal com esse link.",
    ),
    (
        "No channels yet. Paste a channel's link above to follow it.",
        "Nenhum canal ainda. Cole o link de um canal acima para segui-lo.",
    ),
    ("{count} followers", "{count} seguidores"),
    ("{count}K followers", "{count} mil seguidores"),
    ("{count}M followers", "{count} mi de seguidores"),
    ("This post was deleted", "Esta publicação foi apagada"),
    ("Edited", "Editada"),
    ("Mute updates", "Silenciar atualizações"),
    ("Unmute updates", "Ativar atualizações"),
    ("Unfollow", "Deixar de seguir"),
    ("Loading…", "Carregando…"),
    ("Earlier posts", "Publicações anteriores"),
    (
        "Pick a channel to read it here",
        "Escolha um canal para ler aqui",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
