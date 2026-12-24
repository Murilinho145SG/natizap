//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Show every call", "Mostrar todas as chamadas"),
    ("Show missed calls", "Mostrar chamadas perdidas"),
    ("No missed calls", "Nenhuma chamada perdida"),
    (
        "Calls you could not answer show up here.",
        "As chamadas que você não atendeu aparecem aqui.",
    ),
    ("No calls yet", "Nenhuma chamada ainda"),
    (
        "Calls you make or receive show up here.",
        "As chamadas que você faz ou recebe aparecem aqui.",
    ),
    (
        "{caller} · group video call",
        "{caller} · chamada de vídeo em grupo",
    ),
    (
        "{caller} · group voice call",
        "{caller} · ligação de voz em grupo",
    ),
    // The bar, the stage and the floating panel.
    ("Open in its own window", "Abrir em janela"),
    ("Hang up", "Encerrar"),
    ("Calling…", "Chamando…"),
    ("Ringing…", "Chamando…"),
    ("Connecting…", "Conectando…"),
    ("Mute", "Desativar microfone"),
    ("Unmute", "Ativar microfone"),
    (
        "Show the call over the chat",
        "Mostrar a chamada sobre a conversa",
    ),
    ("Show only the bar", "Mostrar só a barra"),
    ("Share your screen", "Compartilhar tela"),
    ("Choosing what to share…", "Escolhendo o que compartilhar…"),
    ("Stop sharing your screen", "Parar de compartilhar a tela"),
    ("No camera found", "Nenhuma câmera encontrada"),
    ("Turn camera off", "Desligar câmera"),
    ("Turn camera on", "Ligar câmera"),
    ("Wants to turn on video", "Quer ligar o vídeo"),
    ("Turn on", "Ligar"),
    ("Not now", "Agora não"),
    ("Call ended", "Chamada encerrada"),
    ("Declined", "Recusada"),
    ("No answer", "Não atendida"),
    ("Call failed: {why}", "A chamada falhou: {why}"),
    ("Good connection", "Conexão boa"),
    ("Unsteady connection", "Conexão instável"),
    ("Poor connection", "Conexão ruim"),
    ("Leave full screen (Esc)", "Sair da tela cheia (Esc)"),
    ("Full screen", "Tela cheia"),
    ("Where the call shows", "Onde a chamada aparece"),
    ("Over the chat", "Sobre a conversa"),
    ("Fill the chat's area", "Ocupar a área da conversa"),
    ("Float as a small picture", "Flutuar em miniatura"),
    ("Only the bar", "Só a barra"),
    ("Show over the chat", "Mostrar sobre a conversa"),
    ("Camera off", "Câmera desligada"),
    ("Show everyone side by side", "Mostrar todos lado a lado"),
    ("Focus on them", "Destacar a outra pessoa"),
    ("You", "Você"),
    ("Your screen", "Sua tela"),
    ("Call", "Chamada"),
    // The menu of how the other end is heard.
    ("Volume", "Volume"),
    ("Mute for me", "Silenciar para mim"),
    (
        "Only you hear the change: they are not told.",
        "Só você ouve a mudança: a pessoa não é avisada.",
    ),
    (
        "Their microphone is off",
        "O microfone da pessoa está desligado",
    ),
    ("Muted for you", "Silenciada para você"),
    // A call ringing.
    ("Decline", "Recusar"),
    ("Answer", "Atender"),
    ("Incoming video call", "Chamada de vídeo recebida"),
    ("Incoming voice call", "Ligação de voz recebida"),
    (
        "Calling you · answering ends your call",
        "Chamando você · atender encerra sua chamada",
    ),
    // The shortcuts.
    ("Mute or unmute", "Desativar ou ativar microfone"),
    ("Turn the camera on or off", "Ligar ou desligar câmera"),
    // Sharing the screen.
    ("No screens to share", "Nenhuma tela para compartilhar"),
    ("No windows to share", "Nenhuma janela para compartilhar"),
    (
        "Looking for screens and windows…",
        "Procurando telas e janelas…",
    ),
    ("Screens", "Telas"),
    ("Windows", "Janelas"),
    ("Cancel", "Cancelar"),
    // The call history.
    ("Show less", "Mostrar menos"),
    ("Show each call", "Mostrar cada chamada"),
    ("Video call", "Chamada de vídeo"),
    ("Voice call", "Ligação de voz"),
    ("Calls", "Chamadas"),
    ("Missed", "Perdida"),
    ("Incoming", "Recebida"),
    ("Answered elsewhere", "Atendida em outro aparelho"),
    ("Not answered", "Não atendida"),
    ("Outgoing", "Efetuada"),
    ("Video", "Vídeo"),
    ("Voice", "Voz"),
    // The settings page.
    ("Kalimba", "Kalimba"),
    ("Guitar", "Violão"),
    ("Electric piano", "Piano elétrico"),
    ("System default", "Padrão do sistema"),
    ("Microphone", "Microfone"),
    ("Speaker", "Alto-falante"),
    ("Camera", "Câmera"),
    ("Ringtone", "Toque"),
    (
        "What a call coming in rings with. Choosing one plays it.",
        "O som de uma chamada recebida. Escolher um toque o reproduz.",
    ),
    ("Looking for devices…", "Procurando dispositivos…"),
    // Live captions.
    ("Turn captions on or off", "Ativar ou desativar as legendas"),
    ("Turn captions on", "Ativar legendas"),
    ("Turn captions off", "Desativar legendas"),
    (
        "Translate captions into your language",
        "Traduzir as legendas para o seu idioma",
    ),
    (
        "Show captions as said",
        "Mostrar as legendas como foram ditas",
    ),
    (
        "Captions could not start",
        "Não foi possível ativar as legendas",
    ),
    (
        "Downloading the speech model…",
        "Baixando o modelo de fala…",
    ),
    (
        "Downloading the translation models…",
        "Baixando os modelos de tradução…",
    ),
    (
        "Captions are not translated",
        "As legendas não estão sendo traduzidas",
    ),
    ("Listening…", "Ouvindo…"),
    (
        "Show captions on this computer?",
        "Mostrar legendas neste computador?",
    ),
    (
        "natizap downloads a {size} MB speech model once. What the other end says is \
         then written down here: their voice never leaves your computer.",
        "O natizap baixa uma vez um modelo de fala de {size} MB. O que a outra pessoa \
         diz passa a ser escrito aqui: a voz dela nunca sai do seu computador.",
    ),
    ("Download and show captions", "Baixar e mostrar legendas"),
    (
        "Translate captions on this computer?",
        "Traduzir as legendas neste computador?",
    ),
    (
        "natizap downloads {size} MB of translation models once. Captions are then \
         translated here: they never leave your computer.",
        "O natizap baixa uma vez {size} MB de modelos de tradução. As legendas passam a \
         ser traduzidas aqui: elas nunca saem do seu computador.",
    ),
    ("Download and translate", "Baixar e traduzir"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
