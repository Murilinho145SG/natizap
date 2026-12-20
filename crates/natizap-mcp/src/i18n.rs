//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`. The
//! tools, their descriptions and what they answer stay in English: they
//! are read by agents, not people.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    // The settings page.
    ("No agent connected", "Nenhum agente conectado"),
    ("Connected now: {agents}", "Conectados agora: {agents}"),
    ("Add natizap to an agent", "Adicionar o natizap a um agente"),
    (
        "Agents reach the natizap running here, so keep it open, or in the tray, while they work.",
        "Os agentes acessam o natizap aberto aqui; por isso, mantenha-o aberto, ou na bandeja, \
         enquanto eles trabalham.",
    ),
    ("Copied", "Copiado"),
    ("Copy", "Copiar"),
    (
        "Let AI agents use natizap",
        "Permitir que agentes de IA usem o natizap",
    ),
    (
        "Agents such as Claude Code or Codex can list your chats and contacts and read and search \
         your messages.",
        "Agentes como o Claude Code ou o Codex podem listar suas conversas e contatos e ler e \
         pesquisar suas mensagens.",
    ),
    (
        "Let agents send messages",
        "Permitir que agentes enviem mensagens",
    ),
    (
        "Off, agents only read. Your agent may still ask you before each message it sends.",
        "Desativado, os agentes apenas leem. Seu agente ainda pode pedir sua confirmação antes de \
         cada mensagem que enviar.",
    ),
    (
        "Let agents send files from a folder",
        "Permitir que agentes enviem arquivos de uma pasta",
    ),
    (
        "Only files in the folder you choose can be sent, so an agent never sends anything else on \
         this computer.",
        "Só os arquivos da pasta que você escolher podem ser enviados; assim, um agente nunca \
         envia outra coisa deste computador.",
    ),
    ("Choose folder…", "Escolher pasta…"),
    ("Choose folder", "Escolher pasta"),
    ("Stop", "Parar"),
    ("Run in a terminal:", "Execute em um terminal:"),
    (
        "Add to %APPDATA%\\Claude\\claude_desktop_config.json (Settings → Developer → Edit Config), \
         then restart Claude:",
        "Adicione a %APPDATA%\\Claude\\claude_desktop_config.json (Settings → Developer → Edit \
         Config) e reinicie o Claude:",
    ),
    (
        "Add to ~/Library/Application Support/Claude/claude_desktop_config.json (Settings → \
         Developer → Edit Config), then restart Claude:",
        "Adicione a ~/Library/Application Support/Claude/claude_desktop_config.json (Settings → \
         Developer → Edit Config) e reinicie o Claude:",
    ),
    (
        "Add to claude_desktop_config.json (Settings → Developer → Edit Config), then restart \
         Claude:",
        "Adicione a claude_desktop_config.json (Settings → Developer → Edit Config) e reinicie o \
         Claude:",
    ),
    (
        "Add to ~/.cursor/mcp.json:",
        "Adicione a ~/.cursor/mcp.json:",
    ),
    (
        "Run “MCP: Open User Configuration” from the command palette and add:",
        "Execute “MCP: Open User Configuration” na paleta de comandos e adicione:",
    ),
    // The activity badge and card.
    ("Agents", "Agentes"),
    ("Lately", "Recentes"),
    ("Working…", "Trabalhando…"),
    ("Idle", "Ocioso"),
    (
        "Nothing yet. What an agent reads or sends shows here as it happens.",
        "Nada ainda. O que um agente lê ou envia aparece aqui na hora.",
    ),
    ("{agent} · now", "{agent} · agora"),
    ("“{query}”", "“{query}”"),
    ("Looking through chats", "Vendo as conversas"),
    ("Looking through contacts", "Vendo os contatos"),
    ("Reading", "Lendo"),
    ("Searching for “{query}”", "Pesquisando “{query}”"),
    ("in {chat}", "em {chat}"),
    ("Sending to", "Enviando para"),
    ("{count} chat", "{count} conversa"),
    ("{count} chats", "{count} conversas"),
    ("{count} contact", "{count} contato"),
    ("{count} contacts", "{count} contatos"),
    ("{count} found", "{count} encontradas"),
    ("{count} message", "{count} mensagem"),
    ("{count} messages", "{count} mensagens"),
    ("Sent", "Enviada"),
    // What a chat says while an agent works in it.
    ("{agent} is looking…", "{agent} está procurando…"),
    ("{agent} is reading…", "{agent} está lendo…"),
    ("{agent} is searching…", "{agent} está pesquisando…"),
    ("{agent} is writing…", "{agent} está escrevendo…"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
