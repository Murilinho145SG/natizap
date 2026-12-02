//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    (
        "WhatsApp sends a linked device its history only once. Back it up, \
         and it is never lost.",
        "O WhatsApp envia o histórico a um aparelho conectado uma única vez. \
         Faça backup e ele nunca se perde.",
    ),
    ("Your backup key", "Sua chave de backup"),
    (
        "Keep this key somewhere safe",
        "Guarde esta chave em um lugar seguro",
    ),
    (
        "natizap does not keep it. Without it, no one can open your \
         backups, not even you.",
        "O natizap não a guarda. Sem ela, ninguém abre seus backups, \
         nem você.",
    ),
    ("Copy", "Copiar"),
    ("Save as file…", "Salvar como arquivo…"),
    ("I saved it", "Já guardei"),
    ("Backup key", "Chave de backup"),
    (
        "Backups are sealed with your key",
        "Os backups são protegidos com a sua chave",
    ),
    (
        "Lost it? Make a new one; older backups still need the old key.",
        "Perdeu? Crie outra; os backups antigos continuam pedindo a chave antiga.",
    ),
    ("New key", "Nova chave"),
    ("Turn on backups", "Ativar backups"),
    (
        "natizap makes a key only you keep; backups are sealed with it, so a \
         copy of the folder reveals nothing.",
        "O natizap cria uma chave que só você guarda; os backups são protegidos \
         com ela, então uma cópia da pasta não revela nada.",
    ),
    ("Make a key", "Criar chave"),
    ("No folder chosen", "Nenhuma pasta escolhida"),
    ("Where and when", "Onde e quando"),
    ("Folder", "Pasta"),
    ("Choose…", "Escolher…"),
    ("Choose", "Escolher"),
    ("Manually", "Manual"),
    ("Daily", "Diário"),
    ("Weekly", "Semanal"),
    (
        "Include photos, videos and documents",
        "Incluir fotos, vídeos e documentos",
    ),
    (
        "Larger backups, but nothing to download again.",
        "Backups maiores, mas nada para baixar de novo.",
    ),
    ("Backing up…", "Fazendo backup…"),
    (
        "The last backup failed: {error}",
        "O último backup falhou: {error}",
    ),
    ("Last backup: {when}", "Último backup: {when}"),
    ("No backup yet", "Nenhum backup ainda"),
    ("Back up now", "Fazer backup agora"),
    ("Restore", "Restaurar"),
    ("The backup is ready", "O backup está pronto"),
    (
        "natizap puts it in place when it starts again.",
        "O natizap o coloca no lugar quando abrir de novo.",
    ),
    ("Restart now", "Reiniciar agora"),
    ("Restore from a backup", "Restaurar de um backup"),
    (
        "Replaces the chats and messages here with the backup's. The link to \
         your phone stays.",
        "Substitui as conversas e mensagens daqui pelas do backup. A conexão \
         com o seu celular continua.",
    ),
    ("Choose a backup…", "Escolher um backup…"),
    ("Type the backup's key", "Digite a chave do backup"),
    ("Cancel", "Cancelar"),
    ("that is not a backup key", "isso não é uma chave de backup"),
    (
        "this key does not open this backup",
        "esta chave não abre este backup",
    ),
    (
        "this is not a natizap backup this version can read",
        "este não é um backup do natizap que esta versão consiga ler",
    ),
    ("the backup is damaged", "o backup está danificado"),
    ("Backups", "Backups"),
];
