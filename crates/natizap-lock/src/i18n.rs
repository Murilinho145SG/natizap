//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Immediately", "Imediatamente"),
    ("After 1 minute", "Depois de 1 minuto"),
    ("After 15 minutes", "Depois de 15 minutos"),
    ("After 1 hour", "Depois de 1 hora"),
    ("Password", "Senha"),
    ("natizap is locked", "O natizap está bloqueado"),
    (
        "Type your password to open your chats.",
        "Digite sua senha para abrir suas conversas.",
    ),
    ("Locked chats", "Conversas trancadas"),
    (
        "Type your password to see your locked chats.",
        "Digite sua senha para ver suas conversas trancadas.",
    ),
    ("Unlock", "Desbloquear"),
    ("Open", "Abrir"),
    ("Wrong password. Try again.", "Senha errada. Tente de novo."),
    ("Current password", "Senha atual"),
    ("New password", "Nova senha"),
    ("Repeat it", "Repita a senha"),
    ("Use at least 4 characters.", "Use pelo menos 4 caracteres."),
    ("The passwords do not match.", "As senhas não são iguais."),
    ("Wrong current password.", "A senha atual está errada."),
    ("Turn off", "Desativar"),
    ("Save", "Salvar"),
    (
        "Lock when natizap is in the background",
        "Bloquear quando o natizap estiver em segundo plano",
    ),
    (
        "Asked when natizap opens, and to see locked chats.",
        "Pedida quando o natizap abre e para ver as conversas trancadas.",
    ),
    ("Change password", "Mudar senha"),
    ("App lock", "Bloqueio do app"),
    (
        "Lock natizap with a password",
        "Bloquear o natizap com uma senha",
    ),
    (
        "Keeps others using this computer out of your chats. It does not encrypt them.",
        "Impede que outras pessoas neste computador vejam suas conversas. Não as criptografa.",
    ),
    ("Lock natizap", "Bloquear o natizap"),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
