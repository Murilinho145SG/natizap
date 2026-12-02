//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("{chat} · {count} messages", "{chat} · {count} mensagens"),
    ("New message", "Nova mensagem"),
    ("{count} new messages", "{count} novas mensagens"),
    ("Mark as read", "Marcar como lida"),
    ("Someone", "Alguém"),
    (
        "New messages arrived while you were offline",
        "Chegaram novas mensagens enquanto você estava offline",
    ),
    ("Messages", "Mensagens"),
    ("Groups", "Grupos"),
    ("Play a sound", "Tocar um som"),
    ("Bubble", "Bolha"),
    ("Marimba", "Marimba"),
    ("Soft", "Suave"),
    ("Sounds for other chats", "Sons de outras conversas"),
    (
        "While natizap is in use, chime for chats other than the one open.",
        "Enquanto o natizap estiver em uso, tocar para conversas além da que está aberta.",
    ),
    ("System notifications", "Notificações do sistema"),
    (
        "While natizap is in the background, show new messages in the system's notifications.",
        "Enquanto o natizap estiver em segundo plano, mostrar as novas mensagens nas notificações do sistema.",
    ),
    ("Show message preview", "Mostrar prévia da mensagem"),
    (
        "Show what the message says in the notification, not just who sent it.",
        "Mostrar o conteúdo da mensagem na notificação, não só quem a enviou.",
    ),
    ("Reminder · {chat}", "Lembrete · {chat}"),
    (
        "A message you asked to be reminded of",
        "Uma mensagem que você pediu para lembrar",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
