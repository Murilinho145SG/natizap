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
    ("What's new", "Novidades"),
    (
        "What's new in natizap {version}",
        "Novidades do natizap {version}",
    ),
    ("Release notes", "Notas da versão"),
    ("Show me", "Ver no natizap"),
    ("Back", "Voltar"),
    ("Next", "Avançar"),
    ("Done", "Concluir"),
    ("Close", "Fechar"),
    ("A look of your own", "Do seu jeito"),
    (
        "Choose round, soft or square corners, and let natizap follow the system between a light and a dark theme.",
        "Escolha cantos redondos, suaves ou quadrados, e deixe o natizap seguir o sistema entre um tema claro e um escuro.",
    ),
    ("Stickers from your photos", "Figurinhas das suas fotos"),
    (
        "Right-click a photo in a chat, cut it to a shape, add a sound if you like and send it.",
        "Clique com o botão direito numa foto da conversa, recorte num formato, ponha um som se quiser e envie.",
    ),
    ("Keep what was deleted", "Guarde o que foi apagado"),
    (
        "natizap can keep messages deleted for everyone, and what edited ones said before. It is off until you turn it on.",
        "O natizap pode guardar as mensagens apagadas para todos e o que as editadas diziam antes. Fica desligado até você ligar.",
    ),
    ("A new video player", "Um novo player de vídeo"),
    (
        "Turn the volume down with the slider, the mouse wheel or M. The controls leave while you watch.",
        "Abaixe o volume pelo controle, pela roda do mouse ou com o M. Os controles somem enquanto você assiste.",
    ),
    (
        "Every alert word in one place",
        "Todas as palavras de alerta num lugar só",
    ),
    (
        "Messages that held one of your alert words are listed together. Click one to go to it.",
        "As mensagens que tinham uma das suas palavras de alerta ficam juntas numa lista. Clique em uma para ir até ela.",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
