//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("No updates", "Nenhuma atualização"),
    (
        "Your contacts' status from the last day shows up here.",
        "O status dos seus contatos do último dia aparece aqui.",
    ),
    ("{when} · {count} updates", "{when} · {count} atualizações"),
    (
        "Tap to add a status update",
        "Toque para adicionar uma atualização de status",
    ),
    ("My status", "Meu status"),
    ("Status", "Status"),
    ("Add status", "Adicionar status"),
    ("Recent updates", "Atualizações recentes"),
    ("Viewed updates", "Atualizações vistas"),
    ("Today, {time}", "Hoje, {time}"),
    ("Yesterday, {time}", "Ontem, {time}"),
    ("Reply…", "Responder…"),
    ("Close (Esc)", "Fechar (Esc)"),
    ("Save as…", "Salvar como…"),
    ("Saved", "Salvo"),
    ("Another reaction", "Outra reação"),
    (
        "Could not react: {error}",
        "Não foi possível reagir: {error}",
    ),
    (
        "This status is no longer available to save.",
        "Este status não está mais disponível para salvar.",
    ),
    (
        "Could not save the status: {error}",
        "Não foi possível salvar o status: {error}",
    ),
    ("Seen by {count}", "Visto por {count}"),
    (
        "Recording… press the microphone to send",
        "Gravando… aperte o microfone para enviar",
    ),
    ("Send voice reply", "Enviar resposta de voz"),
    ("Record a voice reply", "Gravar uma resposta de voz"),
    ("Type a status", "Digite um status"),
    ("Choose", "Escolher"),
    ("Write something to post", "Escreva algo para publicar"),
    ("Post a status", "Publicar um status"),
    ("Text", "Texto"),
    ("Photo or video", "Foto ou vídeo"),
    ("Posting…", "Publicando…"),
    ("Post", "Publicar"),
    (
        "Only photos and MP4 videos can be posted as a status.",
        "Só fotos e vídeos MP4 podem ser publicados como status.",
    ),
    (
        "Your contacts are not known yet.",
        "Seus contatos ainda não são conhecidos.",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
