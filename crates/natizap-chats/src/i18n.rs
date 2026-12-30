//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("No chats in this list", "Nenhuma conversa nesta lista"),
    ("Add a caption", "Adicionar legenda"),
    ("Add to list…", "Adicionar à lista…"),
    ("New list…", "Nova lista…"),
    ("New list", "Nova lista"),
    ("List name", "Nome da lista"),
    ("Create", "Criar"),
    (
        "It shows on your phone too. Put chats in it from their menu.",
        "Ela aparece no celular também. Coloque conversas nela pelo menu de cada uma.",
    ),
    (
        "You already have a list with that name.",
        "Você já tem uma lista com esse nome.",
    ),
    (
        "Could not make the list: {error}",
        "Não foi possível criar a lista: {error}",
    ),
    ("Group info", "Dados do grupo"),
    ("Contact info", "Dados do contato"),
    ("Leave group", "Sair do grupo"),
    ("Leave {name}?", "Sair de {name}?"),
    (
        "You will stop getting its messages. An admin can add you again.",
        "Você deixará de receber as mensagens dele. Um admin pode adicionar você de novo.",
    ),
    (
        "Could not leave the group: {error}",
        "Não foi possível sair do grupo: {error}",
    ),
    ("Load earlier messages", "Carregar mensagens antigas"),
    // The list.
    ("Chats", "Conversas"),
    ("Search", "Pesquisar"),
    ("Mark all as read", "Marcar todas como lidas"),
    ("Back", "Voltar"),
    ("Archived", "Arquivadas"),
    (
        "These chats stay archived when new messages arrive. To change this, open WhatsApp on your phone: Settings > Chats.",
        "Estas conversas continuam arquivadas quando chegam novas mensagens. Para mudar isso, abra o WhatsApp no seu celular: Configurações > Conversas.",
    ),
    ("No chats yet", "Nenhuma conversa ainda"),
    (
        "Messages you send or receive on your phone will show up here.",
        "As mensagens que você enviar ou receber no celular vão aparecer aqui.",
    ),
    ("{name} (You)", "{name} (você)"),
    ("You: {message}", "Você: {message}"),
    ("Draft:", "Rascunho:"),
    ("Yesterday", "Ontem"),
    // Filters.
    ("All", "Tudo"),
    ("Unread", "Não lidas"),
    ("Favorites", "Favoritas"),
    ("Groups", "Grupos"),
    ("No chats here", "Nenhuma conversa aqui"),
    ("You're all caught up", "Você está em dia"),
    (
        "No favorites: add them on your phone",
        "Nenhuma favorita: adicione pelo celular",
    ),
    ("No groups", "Nenhum grupo"),
    // Typing.
    ("typing…", "digitando…"),
    ("recording audio…", "gravando áudio…"),
    ("{name} is typing…", "{name} está digitando…"),
    ("{name} is recording audio…", "{name} está gravando áudio…"),
    (
        "{count} people are typing…",
        "{count} pessoas estão digitando…",
    ),
    ("Someone", "Alguém"),
    // The right-click menu and its questions.
    ("Open beside", "Abrir ao lado"),
    ("Open in new tab", "Abrir em nova guia"),
    ("Archive chat", "Arquivar conversa"),
    ("Unarchive chat", "Desarquivar conversa"),
    ("Lock chat", "Trancar conversa"),
    (
        "Let through Do not disturb",
        "Deixar passar no Não perturbe",
    ),
    (
        "Stop letting through Do not disturb",
        "Parar de deixar passar no Não perturbe",
    ),
    ("Unlock chat", "Destrancar conversa"),
    ("Locked chats", "Conversas trancadas"),
    (
        "Locked on this computer: they stay out of the list, and their notifications \
         say only that a message arrived.",
        "Trancadas neste computador: ficam fora da lista, e as notificações delas \
         dizem apenas que chegou uma mensagem.",
    ),
    ("Mute notifications", "Silenciar notificações"),
    ("Unmute notifications", "Reativar notificações"),
    ("Pin chat", "Fixar conversa"),
    ("Unpin chat", "Desafixar conversa"),
    ("Mark as read", "Marcar como lida"),
    ("Mark as unread", "Marcar como não lida"),
    ("Block", "Bloquear"),
    ("Unblock", "Desbloquear"),
    ("Clear chat", "Limpar conversa"),
    ("Delete chat", "Apagar conversa"),
    ("Block {name}?", "Bloquear {name}?"),
    (
        "Blocked contacts cannot call you or send you messages. They are not told.",
        "Contatos bloqueados não podem ligar para você nem enviar mensagens. Eles não são avisados.",
    ),
    ("Clear this chat?", "Limpar esta conversa?"),
    (
        "Its messages are removed from this computer and your phone. Starred messages stay.",
        "As mensagens dela são apagadas deste computador e do seu celular. As mensagens favoritas ficam.",
    ),
    (
        "Delete the chat with {name}?",
        "Apagar a conversa com {name}?",
    ),
    (
        "The chat and its messages are removed from this computer and your phone.",
        "A conversa e as mensagens dela são apagadas deste computador e do seu celular.",
    ),
    ("Cancel", "Cancelar"),
    (
        "You can only pin up to {count} chats",
        "Você só pode fixar até {count} conversas",
    ),
    (
        "Unpin another chat to pin this one.",
        "Desafixe outra conversa para fixar esta.",
    ),
    ("OK", "OK"),
    // The picker.
    ("Choose up to {most} chats", "Escolha até {most} conversas"),
    ("{count} of {most} chosen", "{count} de {most} escolhidas"),
    ("Choose people", "Escolha pessoas"),
    ("{count} chosen", "{count} escolhidas"),
    ("Send", "Enviar"),
    // The switcher.
    (
        "Search chats, contacts or a number",
        "Pesquisar conversas, contatos ou um número",
    ),
    ("to move", "para mover"),
    ("to open", "para abrir"),
    ("to close", "para fechar"),
    ("New chat", "Nova conversa"),
    // Shortcuts.
    ("Go to a chat", "Ir para uma conversa"),
    ("Previous chat", "Conversa anterior"),
    ("Next chat", "Próxima conversa"),
    ("Next unread chat", "Próxima conversa não lida"),
    ("Chat 1 to 9 in the list", "Conversa 1 a 9 da lista"),
    ("Chat in the list", "Conversa da lista"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
