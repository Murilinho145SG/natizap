//! This crate's text in Brazilian Portuguese; see `natizap_ui::i18n`.

use natizap_ui::Catalog;

/// The translations of this crate's text.
pub const PT_BR: Catalog = &[
    ("Favorites", "Favoritas"),
    ("Without sound", "Sem som"),
    ("With sound", "Com som"),
    (
        "No stickers without sound yet.",
        "Nenhuma figurinha sem som ainda.",
    ),
    (
        "No stickers with sound yet.",
        "Nenhuma figurinha com som ainda.",
    ),
    (
        "This pack is empty. Right-click a sticker, here or in a chat, to keep it here.",
        "Este pacote está vazio. Clique com o botão direito em uma figurinha, aqui ou em uma \
         conversa, para guardá-la nele.",
    ),
    ("Only on this computer", "Só neste computador"),
    (
        "Packs stay on this computer. Favorites also show on your phone.",
        "Os pacotes ficam neste computador. As favoritas também aparecem no celular.",
    ),
    ("New pack", "Novo pacote"),
    ("Rename pack", "Renomear pacote"),
    ("Delete pack", "Apagar pacote"),
    ("Delete {name}?", "Apagar {name}?"),
    (
        "Its stickers that are in no other pack nor among the favorites go with it.",
        "As figurinhas que não estão em outro pacote nem nas favoritas vão junto.",
    ),
    ("Pack name", "Nome do pacote"),
    ("Author (optional)", "Autor (opcional)"),
    ("Keep in packs", "Guardar em pacotes"),
    ("Done", "Concluir"),
    ("Save", "Salvar"),
    (
        "That file is not a photo natizap can read",
        "Esse arquivo não é uma foto que o natizap consiga ler",
    ),
    ("Create sticker", "Criar figurinha"),
    ("Edit sticker", "Editar figurinha"),
    ("Sticker's sound", "Som da figurinha"),
    ("Choose", "Escolher"),
    ("Choose a photo", "Escolher uma foto"),
    ("Another photo", "Outra foto"),
    ("Whole photo", "Foto inteira"),
    ("Square", "Quadrado"),
    ("Circle", "Círculo"),
    ("Zoom", "Zoom"),
    ("Add a sound", "Adicionar um som"),
    ("Remove the sound", "Remover o som"),
    ("Add text", "Adicionar texto"),
    ("Remove the text", "Remover o texto"),
    ("Write something", "Escreva algo"),
    ("Outline", "Contorno"),
    ("Text size", "Tamanho do texto"),
    ("Play", "Reproduzir"),
    ("Stop", "Parar"),
    ("Starts at {seconds} s", "Começa em {seconds} s"),
    ("Lasts {seconds} s", "Dura {seconds} s"),
    (
        "natizap found no sound in that file",
        "O natizap não encontrou som nesse arquivo",
    ),
    (
        "The sticker could not be made",
        "Não foi possível criar a figurinha",
    ),
    ("Create", "Criar"),
    ("Cancel", "Cancelar"),
    ("Send", "Enviar"),
    ("Add to favorites", "Adicionar às favoritas"),
    ("Remove from favorites", "Remover das favoritas"),
    (
        "No favorites yet. Click a sticker in a chat and add it to your favorites.",
        "Nenhuma favorita ainda. Clique em uma figurinha em uma conversa e adicione às favoritas.",
    ),
    (
        "Only your phone still has this one. Send it once from your phone, in any chat, to have it here.",
        "Só o seu celular ainda tem esta. Envie-a uma vez pelo celular, em qualquer conversa, para tê-la aqui.",
    ),
];

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_sound() {
        natizap_ui::i18n::check(super::PT_BR);
    }
}
