//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    // Business hours.
    ("Closed today", "Fechado hoje"),
    ("Closed", "Fechado"),
    ("Open 24 hours", "Aberto 24 horas"),
    ("By appointment only", "Somente com hora marcada"),
    ("Open now", "Aberto agora"),
    ("Closed now", "Fechado agora"),
    // Business details.
    ("Description", "Descrição"),
    ("Address", "Endereço"),
    ("Email", "E-mail"),
    ("Website", "Site"),
    ("Category", "Categoria"),
    ("Business hours", "Horário de funcionamento"),
    // The profile panel.
    ("Group info", "Dados do grupo"),
    ("Business info", "Dados da empresa"),
    ("Contact info", "Dados do contato"),
    ("Close", "Fechar"),
    ("Message", "Mensagem"),
    ("{name} (You)", "{name} (você)"),
    ("Community group", "Grupo da comunidade"),
    ("Group", "Grupo"),
    ("{kind} · {count} members", "{kind} · {count} membros"),
    ("About", "Recado"),
    ("1 group in common", "1 grupo em comum"),
    ("{count} groups in common", "{count} grupos em comum"),
    // Group members.
    ("{count} members", "{count} membros"),
    ("View all ({count} more)", "Ver todos (mais {count})"),
    ("You", "Você"),
    ("Group admin", "Admin do grupo"),
    (
        "Created by {creator} on {date} at {time}",
        "Criado por {creator} em {date} às {time}",
    ),
    ("Created by {creator}", "Criado por {creator}"),
    ("Created on {date} at {time}", "Criado em {date} às {time}"),
    // Encryption.
    ("Encryption", "Criptografia"),
    (
        "Messages and calls are end-to-end encrypted. Click to verify.",
        "As mensagens e chamadas são protegidas com a criptografia de ponta a ponta. Clique para confirmar.",
    ),
    (
        "Messages and calls are end-to-end encrypted.",
        "As mensagens e chamadas são protegidas com a criptografia de ponta a ponta.",
    ),
    (
        "Working out the security code…",
        "Calculando o código de segurança…",
    ),
    (
        "The security code could not be worked out. Check the connection and try again.",
        "Não foi possível calcular o código de segurança. Verifique a conexão e tente de novo.",
    ),
    ("Verify security code", "Confirmar código de segurança"),
    (
        "Messages and calls with {name} are end-to-end encrypted. To be sure they reach only them, compare these numbers with the ones on their phone, in this chat's contact info, under Encryption.",
        "As mensagens e chamadas com {name} são protegidas com a criptografia de ponta a ponta. Para ter certeza de que só chegam a essa pessoa, compare estes números com os do celular dela, nos dados do contato desta conversa, em Criptografia.",
    ),
    ("Copy", "Copiar"),
    ("Done", "Concluir"),
    // Chat sections.
    ("Media, links and docs", "Mídia, links e docs"),
    ("Starred messages", "Mensagens favoritas"),
    ("Mute notifications", "Silenciar notificações"),
    ("Disappearing messages", "Mensagens temporárias"),
    ("Off", "Desativadas"),
    ("COMING UP", "EM BREVE"),
    // Your own profile.
    ("Name", "Nome"),
    ("{field} can't be empty", "{field} não pode ficar vazio"),
    (
        "{field} can be at most {limit} characters ({count} now)",
        "{field} pode ter no máximo {limit} caracteres ({count} agora)",
    ),
    (
        "Could not change the picture: {error}",
        "Não foi possível mudar a foto: {error}",
    ),
    (
        "Could not change your name: {error}",
        "Não foi possível mudar seu nome: {error}",
    ),
    (
        "Could not change your about: {error}",
        "Não foi possível mudar seu recado: {error}",
    ),
    ("Choose", "Escolher"),
    (
        "That file is not a photo natizap can read",
        "Esse arquivo não é uma foto que o natizap consiga ler",
    ),
    (
        "Change these from WhatsApp Business on your phone.",
        "Altere estes dados pelo WhatsApp Business no seu celular.",
    ),
    ("Updating…", "Atualizando…"),
    ("Change photo", "Mudar foto"),
    ("Upload photo", "Carregar foto"),
    ("Remove photo", "Remover foto"),
    ("Save (Enter)", "Salvar (Enter)"),
    ("Loading…", "Carregando…"),
    (
        "WhatsApp is busy; it loads next time",
        "O WhatsApp está ocupado; carrega da próxima vez",
    ),
    ("Change name", "Mudar nome"),
    ("Change about", "Mudar recado"),
    ("Back to chats", "Voltar às conversas"),
    ("Profile", "Perfil"),
    ("Phone", "Telefone"),
    // Running a group.
    ("Group name", "Nome do grupo"),
    ("Group description", "Descrição do grupo"),
    ("Edit group name", "Editar nome do grupo"),
    ("Edit group description", "Editar descrição do grupo"),
    ("Change group photo", "Mudar foto do grupo"),
    ("Add members", "Adicionar membros"),
    ("Invite via link", "Convidar por link"),
    ("Reset link", "Redefinir link"),
    ("Link copied", "Link copiado"),
    (
        "Only admins can send messages",
        "Só admins podem enviar mensagens",
    ),
    (
        "Only admins can edit group info",
        "Só admins podem editar os dados do grupo",
    ),
    ("{count} asking to join", "{count} pedindo para entrar"),
    ("Approve", "Aprovar"),
    ("Decline", "Recusar"),
    ("Leave group", "Sair do grupo"),
    ("Leave this group?", "Sair deste grupo?"),
    (
        "You will stop getting its messages. An admin can add you again.",
        "Você deixará de receber as mensagens dele. Um admin pode adicionar você de novo.",
    ),
    ("Cancel", "Cancelar"),
    ("Make group admin", "Tornar admin do grupo"),
    ("Dismiss as admin", "Remover como admin"),
    ("Remove from group", "Remover do grupo"),
    (
        "Could not rename the group: {error}",
        "Não foi possível renomear o grupo: {error}",
    ),
    (
        "Could not change the description: {error}",
        "Não foi possível mudar a descrição: {error}",
    ),
    ("Your tag in this group", "Sua etiqueta neste grupo"),
    ("None", "Nenhuma"),
    (
        "Could not change your tag: {error}",
        "Não foi possível mudar sua etiqueta: {error}",
    ),
    (
        "Could not change the group's members: {error}",
        "Não foi possível mudar os membros do grupo: {error}",
    ),
    (
        "{count} could not be added or changed: their privacy settings may not allow it",
        "{count} não puderam ser adicionados ou alterados: a privacidade deles pode não permitir",
    ),
    (
        "Could not change the group's settings: {error}",
        "Não foi possível mudar as configurações do grupo: {error}",
    ),
    (
        "Could not get the invite link: {error}",
        "Não foi possível obter o link de convite: {error}",
    ),
    (
        "Could not answer the request: {error}",
        "Não foi possível responder ao pedido: {error}",
    ),
    (
        "Could not leave the group: {error}",
        "Não foi possível sair do grupo: {error}",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
