//! The interface's language: every crate's catalog, installed at startup
//! and again whenever the user picks another language.

use gpui::{App, Entity};
use natizap_themes::{LanguageChosen, ThemeBook};
use natizap_ui::{Catalog, set_language};

/// Every crate's translations.
const CATALOGS: &[Catalog] = &[
    PT_BR,
    natizap_ui::i18n::PT_BR,
    natizap_protocol::PT_BR,
    natizap_themes::PT_BR,
    natizap_calendar::PT_BR,
    natizap_channels::PT_BR,
    natizap_groups::PT_BR,
    natizap_session::PT_BR,
    natizap_messages::PT_BR,
    natizap_chats::PT_BR,
    natizap_contacts::PT_BR,
    natizap_status::PT_BR,
    natizap_stickers::PT_BR,
    natizap_notifications::PT_BR,
    natizap_calls::PT_BR,
    natizap_mcp::PT_BR,
    natizap_backup::PT_BR,
    natizap_lock::PT_BR,
    natizap_layout::PT_BR,
    natizap_accounts::PT_BR,
    natizap_update::PT_BR,
    natizap_tray::PT_BR,
    natizap_player::PT_BR,
];

/// The binary's own text: the rail, the settings' categories, what shows
/// with no chat open and the shortcuts it declares.
const PT_BR: Catalog = &[
    (
        "Or start from one of these",
        "Ou comece por uma destas opções",
    ),
    (
        "Each one stays up for a day",
        "Cada um fica no ar por um dia",
    ),
    (
        "The button beside each one calls back",
        "O botão ao lado de cada uma liga de volta",
    ),
    (
        "The ones you are not in can be joined",
        "Dá para entrar nos que você ainda não participa",
    ),
    (
        "Paste a link in the list to follow another",
        "Cole um link na lista para seguir outro",
    ),
    (
        "Write one in the list, with its day or time",
        "Escreva um na lista, com o dia ou a hora",
    ),
    ("By name or by number", "Pelo nome ou pelo número"),
    (
        "With a contact or any number",
        "Com um contato ou qualquer número",
    ),
    ("Every action, by its name", "Todas as ações, pelo nome"),
    (
        "Your contacts see it for a day",
        "Seus contatos veem por um dia",
    ),
    (
        "Call from the top of a chat",
        "Ligue pelo topo de uma conversa",
    ),
    ("Pick who is in it", "Escolha quem participa"),
    ("Coming up", "A seguir"),
    ("Chats", "Conversas"),
    ("Status", "Status"),
    ("Status · new updates", "Status · novas atualizações"),
    ("Calls", "Chamadas"),
    ("Calendar", "Agenda"),
    ("Channels", "Canais"),
    ("Communities", "Comunidades"),
    ("Community", "Comunidade"),
    (
        "Pick a group to open its chat",
        "Escolha um grupo para abrir a conversa",
    ),
    (
        "Pick a channel to read it here",
        "Escolha um canal para ler aqui",
    ),
    ("Calendar · plans to add", "Agenda · planos para adicionar"),
    ("Settings", "Configurações"),
    ("Profile", "Perfil"),
    ("Appearance", "Aparência"),
    ("Notifications", "Notificações"),
    ("Agents", "Agentes"),
    ("Privacy", "Privacidade"),
    ("Window", "Janela"),
    ("About natizap", "Sobre o natizap"),
    (
        "natizap is free software: you may share it and change it under the GNU Affero \
         General Public License, version 3 or later. It comes with no warranty.",
        "O natizap é software livre: você pode compartilhá-lo e modificá-lo sob a GNU Affero \
         General Public License, versão 3 ou posterior. Ele vem sem nenhuma garantia.",
    ),
    ("Source code", "Código-fonte"),
    ("License", "Licença"),
    (
        "Pick a chat to read it here",
        "Escolha uma conversa para ler aqui",
    ),
    ("Go to a chat", "Ir para uma conversa"),
    (
        "Pick someone's status to watch it",
        "Escolha o status de alguém para ver",
    ),
    (
        "Pick a call to open its chat",
        "Escolha uma chamada para abrir a conversa",
    ),
    (
        "Pick an event to open its chat",
        "Escolha um evento para abrir a conversa",
    ),
    (
        "End-to-end encrypted",
        "Protegido com a criptografia de ponta a ponta",
    ),
    ("Forward to", "Encaminhar para"),
    ("Share contacts", "Compartilhar contatos"),
    ("Next", "Avançar"),
    ("Add", "Adicionar"),
    ("Connecting…", "Conectando…"),
    ("Syncing chats…", "Sincronizando conversas…"),
    ("Not linked", "Não conectado"),
    ("Unlinked", "Desconectado"),
    ("Offline", "Offline"),
    ("Reconnecting…", "Reconectando…"),
    (
        "The connection dropped. natizap keeps trying.",
        "A conexão caiu. O natizap continua tentando.",
    ),
    ("General", "Geral"),
    ("Go to", "Ir para"),
    ("Conversation", "Conversa"),
    ("Keyboard shortcuts", "Atalhos de teclado"),
    ("Command palette", "Paleta de comandos"),
    ("Go back", "Voltar"),
    ("Go forward", "Avançar"),
    ("Components", "Componentes"),
    ("Restart", "Reiniciar"),
    ("Panes", "Painéis"),
    ("Split right", "Dividir à direita"),
    ("Split down", "Dividir abaixo"),
    ("New tab", "Nova guia"),
    ("New tab (Ctrl+T)", "Nova guia (Ctrl+T)"),
    (
        "Passing tab: send a message or double click to keep it",
        "Guia de passagem: mande uma mensagem ou clique duas vezes para fixá-la",
    ),
    ("Close tab", "Fechar guia"),
    ("Close window", "Fechar janela"),
    ("Next tab", "Próxima guia"),
    ("Previous tab", "Guia anterior"),
    ("New space", "Novo espaço"),
    ("Next space", "Próximo espaço"),
    ("Previous space", "Espaço anterior"),
    ("Space {n}", "Espaço {n}"),
    ("Maximize pane", "Maximizar painel"),
    ("Move between panes", "Mover entre painéis"),
    ("Pane right", "Painel à direita"),
    ("Pane above", "Painel acima"),
    ("Pane below", "Painel abaixo"),
];

/// Speaks the language `themes` keeps, and follows the user's choice.
pub(crate) fn follow(themes: &Entity<ThemeBook>, cx: &mut App) {
    let language = themes.read(cx).language();
    set_language(language, CATALOGS, cx);
    cx.subscribe(themes, |_, LanguageChosen(language), cx| {
        set_language(*language, CATALOGS, cx);
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[test]
    fn every_catalog_is_sound() {
        for catalog in CATALOGS {
            natizap_ui::i18n::check(catalog);
        }
    }

    #[test]
    fn every_shortcut_reads_in_portuguese() {
        let translated: std::collections::HashSet<&str> = CATALOGS
            .iter()
            .flat_map(|catalog| catalog.iter().map(|(english, _)| *english))
            .collect();
        for group in crate::keys::hotkeys().iter() {
            assert!(
                translated.contains(group.title()),
                "{:?} has no translation",
                group.title()
            );
            for hotkey in group.listed() {
                assert!(
                    translated.contains(hotkey.what()),
                    "{:?} has no translation",
                    hotkey.what()
                );
            }
        }
    }

    #[test]
    fn a_text_reads_the_same_in_every_crate() {
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for (english, translated) in CATALOGS.iter().flat_map(|catalog| catalog.iter()) {
            if let Some(before) = seen.insert(english, translated) {
                assert_eq!(before, *translated, "{english:?} is translated two ways");
            }
        }
    }
}
