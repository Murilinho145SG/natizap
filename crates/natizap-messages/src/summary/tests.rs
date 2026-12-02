use std::collections::HashMap;

use natizap_protocol::{ChatId, ContentKind, Quote};

use super::{Chat, Digest, Why, digest, reading};
use crate::message::Message;
use crate::testing::text_message;

const ME: &str = "5511900000000@s.whatsapp.net";

/// A message in a group from `who`, the `n`th of the chat.
fn said(n: i64, who: &str, text: &str) -> Message {
    let mut message = text_message(&format!("m{n}"), 1_700_000_000 + n * 60, false, text);
    message.chat = ChatId::new("120363000000000000@g.us");
    message.sender = Some(ChatId::new(&format!("{who}@s.whatsapp.net")));
    message.author = Some(who.to_owned());
    message
}

fn mine(n: i64, text: &str) -> Message {
    let mut message = said(n, "me", text);
    message.from_me = true;
    message.sender = None;
    message
}

fn sum_up(messages: &[Message], unread: usize, reactions: &HashMap<String, usize>) -> Digest {
    let own = [ChatId::new(ME)];
    let name_of = |message: &Message| message.author.clone().unwrap_or_default();
    let digest = digest(&Chat {
        messages,
        unread,
        reactions,
        own: &own,
        admins: &[ChatId::new("ana@s.whatsapp.net")],
        one_to_one: false,
        name_of: &name_of,
    });
    let Some(digest) = digest else {
        panic!("there are messages to sum up");
    };
    digest
}

fn ids(picks: &[super::Pick]) -> Vec<&str> {
    picks.iter().map(|pick| pick.id.as_str()).collect()
}

/// A group's evening, in Portuguese: plans for a barbecue amid chatter.
fn evening() -> Vec<Message> {
    vec![
        mine(0, "Alguém sabe se o churrasco de sábado está de pé?"),
        said(1, "bia", "kkkkkk"),
        said(2, "caio", "ok"),
        said(
            3,
            "ana",
            "O churrasco de sábado está confirmado, começa às 13h na casa do Caio",
        ),
        said(4, "bia", "Quem leva o carvão para o churrasco?"),
        said(5, "caio", "Eu levo o carvão e a carne do churrasco"),
        said(6, "bia", "boa"),
        said(7, "caio", "@5511900000000 você traz as bebidas?"),
        said(8, "bia", "kkkk"),
        said(9, "ana", "Mapa da casa: https://maps.example.org/caio"),
    ]
}

#[test]
fn counts_who_wrote_what_the_user_missed() {
    let digest = sum_up(&evening(), 0, &HashMap::new());
    // Everything after the user's own question.
    assert_eq!(digest.messages, 9);
    assert_eq!(
        digest.people,
        [
            ("bia".to_owned(), 4),
            ("caio".to_owned(), 3),
            ("ana".to_owned(), 2)
        ]
    );
    assert_eq!(digest.span.0, evening()[1].sent_at);
    assert_eq!(digest.span.1, evening()[9].sent_at);
}

#[test]
fn finds_what_involves_the_user() {
    let mut messages = evening();
    messages[3].quote = Some(Quote {
        id: "m0".to_owned(),
        sender: None,
        summary: None,
    });
    let digest = sum_up(&messages, 0, &HashMap::new());
    let involving: Vec<(&str, Why)> = digest
        .involving
        .iter()
        .map(|pick| (pick.id.as_str(), pick.why))
        .collect();
    assert_eq!(involving, [("m3", Why::Reply), ("m7", Why::Mention)]);
}

#[test]
fn picks_messages_that_stand_out_and_leaves_chatter_out() {
    let digest = sum_up(&evening(), 0, &HashMap::new());
    let standouts = ids(&digest.standouts);
    // The admin's confirmation, the question everyone answered around,
    // and the link; never a laugh or an "ok".
    for id in ["m3", "m9"] {
        assert!(standouts.contains(&id), "{id} in {standouts:?}");
    }
    for id in ["m1", "m2", "m6", "m8"] {
        assert!(!standouts.contains(&id), "{id} in {standouts:?}");
    }
    // Already listed as involving the user.
    assert!(!standouts.contains(&"m7"));
    // Oldest first.
    let mut sorted = standouts.clone();
    sorted.sort_by_key(|id| id[1..].parse::<u32>().unwrap_or_default());
    assert_eq!(standouts, sorted);
    assert_eq!(digest.topics.first().map(String::as_str), Some("churrasco"));
}

#[test]
fn reactions_lift_a_message() {
    let mut messages = evening();
    messages.push(said(10, "dani", "Comprei os ingressos"));
    let picked = |reactions: &HashMap<String, usize>| {
        let digest = sum_up(&messages, 0, reactions);
        digest.standouts.iter().any(|pick| pick.id == "m10")
    };
    assert!(!picked(&HashMap::new()));
    assert!(picked(&HashMap::from([("m10".to_owned(), 6)])));
}

#[test]
fn does_not_pick_the_same_thing_twice() {
    let messages = vec![
        mine(0, "e aí"),
        said(
            1,
            "bia",
            "A prova de cálculo foi adiada para quinta-feira que vem",
        ),
        said(
            2,
            "caio",
            "A prova de cálculo foi adiada para quinta-feira que vem!!",
        ),
        said(3, "dani", "Alguém tem o resumo de cálculo da prova?"),
    ];
    let digest = sum_up(&messages, 0, &HashMap::new());
    let standouts = ids(&digest.standouts);
    assert!(
        !(standouts.contains(&"m1") && standouts.contains(&"m2")),
        "{standouts:?}"
    );
}

#[test]
fn counts_what_was_shared_and_points_to_the_first() {
    let mut messages = evening();
    let mut photo = said(10, "bia", "");
    photo.kind = ContentKind::Photo;
    photo.text = None;
    let mut document = said(11, "ana", "lista");
    document.kind = ContentKind::Document;
    messages.extend([photo, document]);
    let digest = sum_up(&messages, 0, &HashMap::new());
    assert_eq!(digest.links.as_ref().map(|shared| shared.count), Some(1));
    assert_eq!(
        digest.links.as_ref().map(|shared| shared.first.id.as_str()),
        Some("m9")
    );
    assert_eq!(digest.media.as_ref().map(|shared| shared.count), Some(1));
    assert_eq!(
        digest.documents.as_ref().map(|shared| shared.count),
        Some(1)
    );
}

#[test]
fn sums_up_the_unread_messages_when_there_are_some() {
    let digest = sum_up(&evening(), 3, &HashMap::new());
    assert_eq!(digest.messages, 3);
    assert_eq!(digest.span.0, evening()[7].sent_at);
}

#[test]
fn sums_up_the_recent_talk_when_the_user_wrote_last() {
    let mut messages = evening();
    messages.push(mine(10, "Levo as bebidas sim"));
    assert_eq!(sum_up(&messages, 0, &HashMap::new()).messages, 9);
}

#[test]
fn asks_in_a_one_to_one_chat_are_to_the_user() {
    let messages = vec![
        text_message("a", 1_000, true, "Oi, tudo bem?"),
        text_message("b", 1_060, false, "Tudo! Did you get the report I sent?"),
        text_message("c", 1_120, false, "No rush."),
    ];
    let own = [ChatId::new(ME)];
    let name_of = |_: &Message| "Ana".to_owned();
    let Some(digest) = digest(&Chat {
        messages: &messages,
        unread: 0,
        reactions: &HashMap::new(),
        own: &own,
        admins: &[],
        one_to_one: true,
        name_of: &name_of,
    }) else {
        panic!("there are messages to sum up");
    };
    assert_eq!(ids(&digest.involving), ["b"]);
    assert_eq!(digest.involving[0].why, Why::Question);
}

#[test]
fn nothing_to_sum_up_without_messages_from_others() {
    let messages = vec![mine(0, "alguém?")];
    let own = [ChatId::new(ME)];
    let name_of = |_: &Message| String::new();
    assert!(
        digest(&Chat {
            messages: &messages,
            unread: 0,
            reactions: &HashMap::new(),
            own: &own,
            admins: &[],
            one_to_one: false,
            name_of: &name_of,
        })
        .is_none()
    );
}

#[test]
fn reads_enough_for_replies_to_quote() {
    assert!(reading(0) >= 100);
    assert!(reading(40) > 40);
    assert!(reading(10_000) <= 600);
}
