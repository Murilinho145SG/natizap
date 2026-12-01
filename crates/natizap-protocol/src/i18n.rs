//! The labels this crate gives (kinds of message, timer lengths) in
//! Brazilian Portuguese, for the interface to show them in; it is read by
//! `natizap_ui::i18n` like every crate's catalog.

/// The translations of this crate's labels, each English text and what it
/// reads in Portuguese.
pub const PT_BR: &[(&str, &str)] = &[
    ("Message", "Mensagem"),
    ("Photo", "Foto"),
    ("Video", "Vídeo"),
    ("Voice message", "Mensagem de voz"),
    ("Audio", "Áudio"),
    ("Document", "Documento"),
    ("Sticker", "Figurinha"),
    ("Location", "Localização"),
    ("Contact", "Contato"),
    ("Poll", "Enquete"),
    ("Missed voice call", "Ligação de voz perdida"),
    ("Missed video call", "Chamada de vídeo perdida"),
    ("Voice call", "Ligação de voz"),
    ("Video call", "Chamada de vídeo"),
    ("24 hours", "24 horas"),
    ("7 days", "7 dias"),
    ("30 days", "30 dias"),
    ("90 days", "90 dias"),
];
