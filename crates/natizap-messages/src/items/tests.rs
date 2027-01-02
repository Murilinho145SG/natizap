use natizap_protocol::PersonName;

use super::*;

fn at(day: u32, hour: u32, minute: u32) -> i64 {
    Local
        .with_ymd_and_hms(2026, 11, day, hour, minute, 0)
        .single()
        .map_or(0, |time| time.timestamp())
}

fn message(sent_at: i64, from_me: bool, sender: Option<&str>) -> Message {
    Message {
        chat: ChatId::new("1@g.us"),
        id: sent_at.to_string(),
        from_me,
        sender: sender.map(ChatId::new),
        author: sender.map(|_| "Ana".to_owned()),
        sent_at,
        kind: ContentKind::Text,
        text: Some("hi".into()),
        edited: false,
        deleted: false,
        kept: Kept::default(),
        delivery: Delivery::Sent,
        quote: None,
        media: None,
        media_file: None,
        media_poster: None,
        starred: false,
        sender_phone: None,
        extra: None,
        forwarding: None,
        link: None,
        secret: None,
        view_once: None,
    }
}

fn layout(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            Item::Day(day) => format!("[{day}]"),
            Item::Bubble(bubble) => {
                let side = if bubble.from_me { "me" } else { "them" };
                let burst = if bubble.starts_burst { "+" } else { "" };
                let author = bubble
                    .author
                    .as_ref()
                    .map_or("", |author| author.name.as_ref());
                format!("{burst}{side}{author}")
            }
        })
        .collect()
}

#[test]
fn names_a_member_as_the_address_book_or_they_did() {
    let mut saved = message(1_000, false, Some("309@lid"));
    saved.author = Some("brunao".into());
    let mut chosen = message(9_000, false, Some("410@lid"));
    chosen.author = None;
    let phone = ChatId::new("5511912345678@s.whatsapp.net");
    let members = Members {
        phones: HashMap::from([(ChatId::new("410@lid"), phone.clone())]),
        names: Arc::new(HashMap::from([
            (
                ChatId::new("309@lid"),
                PersonName {
                    saved: Some("Bruno Lima".into()),
                    chosen: None,
                },
            ),
            (
                phone,
                PersonName {
                    saved: None,
                    chosen: Some("Carla".into()),
                },
            ),
        ])),
        ..Members::default()
    };
    let names: Vec<String> = items(
        &[saved, chosen],
        &Addons {
            reactions: &HashMap::new(),
            votes: &HashMap::new(),
        },
        "",
        &members,
    )
    .into_iter()
    .filter_map(|item| match item {
        Item::Bubble(bubble) => bubble.sender.map(|sender| sender.name.to_string()),
        Item::Day(_) => None,
    })
    .collect();
    assert_eq!(names, ["Bruno Lima", "~ Carla"]);
}

#[test]
fn a_name_saved_under_the_number_wins_over_one_chosen_under_the_lid() {
    let (lid, phone) = (
        ChatId::new("309@lid"),
        ChatId::new("5511912345678@s.whatsapp.net"),
    );
    let mut said = message(1_000, false, Some("309@lid"));
    said.author = Some("brunao".into());
    said.sender_phone = Some(phone.clone());
    let members = Members {
        names: Arc::new(HashMap::from([
            (
                lid,
                PersonName {
                    saved: None,
                    chosen: Some("brunao".into()),
                },
            ),
            (
                phone,
                PersonName {
                    saved: Some("Bruno Lima".into()),
                    chosen: None,
                },
            ),
        ])),
        ..Members::default()
    };
    let addons = Addons {
        reactions: &HashMap::new(),
        votes: &HashMap::new(),
    };
    let name = items(&[said], &addons, "", &members)
        .into_iter()
        .find_map(|item| match item {
            Item::Bubble(bubble) => bubble.sender.map(|sender| sender.name.to_string()),
            Item::Day(_) => None,
        });
    assert_eq!(name.as_deref(), Some("Bruno Lima"));
}

#[test]
fn names_a_member_from_their_other_messages_and_the_groups_numbers() {
    let lid = ChatId::new("208@lid");
    let mut named = message(1_000, false, Some("208@lid"));
    named.author = Some("Beatriz".into());
    let mut unnamed = message(5_000, false, Some("208@lid"));
    unnamed.author = None;
    let members = Members {
        community_admins: vec![ChatId::new("5511976543210@s.whatsapp.net")],
        phones: HashMap::from([(lid, ChatId::new("5511976543210@s.whatsapp.net"))]),
        ..Members::default()
    };
    let authors: Vec<(String, Option<String>, Option<String>)> = items(
        &[named, unnamed],
        &Addons {
            reactions: &HashMap::new(),
            votes: &HashMap::new(),
        },
        "",
        &members,
    )
    .into_iter()
    .filter_map(|item| match item {
        Item::Bubble(bubble) => bubble.sender,
        Item::Day(_) => None,
    })
    .map(|author| {
        (
            author.name.to_string(),
            author.phone.map(|phone| phone.to_string()),
            author.role.map(ToString::to_string),
        )
    })
    .collect();
    let expected = (
        "~ Beatriz".to_owned(),
        Some("+55 11 97654-3210".to_owned()),
        Some("Community admin".to_owned()),
    );
    assert_eq!(authors, [expected.clone(), expected]);
}

#[test]
fn separates_days_and_groups_bursts_by_sender_and_time() {
    let ana = Some("5511@s.whatsapp.net");
    let messages = [
        message(at(15, 9, 0), false, ana),
        message(at(16, 10, 0), false, ana),
        message(at(16, 10, 1), false, ana),
        message(at(16, 10, 2), true, None),
        message(at(16, 10, 30), true, None),
    ];

    assert_eq!(
        layout(&items(
            &messages,
            &Addons {
                reactions: &HashMap::new(),
                votes: &HashMap::new(),
            },
            "Ana",
            &Members::default(),
        )),
        [
            "[2026-11-15]",
            "+them~ Ana",
            "[2026-11-16]",
            "+them~ Ana",
            "them",
            "+me",
            "+me"
        ]
    );
}

/// A photo sent `seconds` after 10:00 on the 16th, with `caption`.
fn photo(seconds: i64, caption: Option<&str>) -> Message {
    let mut photo = message(at(16, 10, 0) + seconds, true, None);
    photo.kind = ContentKind::Photo;
    photo.text = caption.map(str::to_owned);
    photo.media = Some(natizap_protocol::Media::default());
    photo
}

/// Each bubble as how many pictures it shows, and its caption.
fn pictures(messages: &[Message]) -> Vec<(usize, Option<String>)> {
    let addons = Addons {
        reactions: &HashMap::new(),
        votes: &HashMap::new(),
    };
    items(messages, &addons, "Ana", &Members::default())
        .iter()
        .filter_map(|item| match item {
            Item::Bubble(bubble) => Some(bubble),
            Item::Day(_) => None,
        })
        .map(|bubble| {
            let caption = match &bubble.body {
                Body::Content { text, .. } => text.as_ref().map(|text| text.text.to_string()),
                _ => None,
            };
            (bubble.album_media().len(), caption)
        })
        .collect()
}

#[test]
fn folds_two_or_more_pictures_sent_together_into_one_album() {
    let burst: Vec<Message> = (0..5)
        .map(|index| photo(index * 2, (index == 4).then_some("trip")))
        .collect();
    assert_eq!(pictures(&burst), [(5, Some("trip".to_owned()))]);

    let pair: Vec<Message> = (0..2).map(|index| photo(index, None)).collect();
    assert_eq!(pictures(&pair), [(2, None)]);

    assert_eq!(pictures(&[photo(0, None)]), [(1, None)]);
}

#[test]
fn a_caption_or_a_pause_ends_an_album() {
    let messages = [
        photo(0, None),
        photo(1, Some("first")),
        photo(2, None),
        photo(3, None),
        photo(4, None),
        photo(5, None),
        // Over a minute later: a picture of its own.
        photo(200, None),
    ];
    assert_eq!(
        pictures(&messages),
        [(2, Some("first".to_owned())), (4, None), (1, None)]
    );
}

#[test]
fn shows_whom_a_mention_names() {
    let mut mention = message(at(16, 10, 0), false, Some("1@lid"));
    mention.text = Some("@5511912345678 and @424242 come".into());
    let names = HashMap::from([(
        ChatId::new("5511912345678@s.whatsapp.net"),
        PersonName {
            saved: Some("Ana".into()),
            chosen: None,
        },
    )]);
    let members = Members {
        names: Arc::new(names),
        ..Members::default()
    };
    let addons = Addons {
        reactions: &HashMap::new(),
        votes: &HashMap::new(),
    };
    let shown = items(&[mention], &addons, "Group", &members);
    let text = shown.iter().find_map(|item| match item {
        Item::Bubble(bubble) => match &bubble.body {
            Body::Content { text, .. } => text.clone(),
            _ => None,
        },
        Item::Day(_) => None,
    });
    let Some(text) = text else {
        panic!("the mention's bubble shows its text");
    };
    // A LID nobody here knows keeps its digits.
    assert_eq!(text.text.as_ref(), "@Ana and @424242 come");
    // Each mention opens its person's profile, by number when known.
    let opened: Vec<(&str, &str)> = text
        .mentions
        .iter()
        .map(|(range, mentioned)| (&text.text[range.clone()], mentioned.profile.as_str()))
        .collect();
    assert_eq!(
        opened,
        [
            ("@Ana", "5511912345678@s.whatsapp.net"),
            ("@424242", "424242@lid")
        ]
    );
}

#[test]
fn a_file_without_pages_says_only_its_type_and_size() {
    let mut apk = message(1_000, true, None);
    apk.kind = ContentKind::Document;
    apk.media = Some(natizap_protocol::Media {
        file_name: Some("app.apk".into()),
        pages: Some(0),
        size: Some(4_000_000),
        ..natizap_protocol::Media::default()
    });
    let detail = media_view(&apk).and_then(|media| media.detail);
    assert_eq!(detail.as_deref(), Some("APK · 4.0 MB"));
}

#[test]
fn only_content_can_be_forwarded() {
    let text = message(1_000, false, None);
    let mut call = message(2_000, false, None);
    call.kind = ContentKind::MissedVoiceCall;
    call.text = None;
    let mut deleted = message(3_000, false, None);
    deleted.deleted = true;
    let addons = Addons {
        reactions: &HashMap::new(),
        votes: &HashMap::new(),
    };
    let shown = items(&[text, call, deleted], &addons, "Ana", &Members::default());
    let forwardable: Vec<(String, bool)> = shown
        .iter()
        .filter_map(|item| match item {
            Item::Bubble(bubble) => Some((bubble.id.to_string(), bubble.forwardable())),
            Item::Day(_) => None,
        })
        .collect();
    assert_eq!(
        forwardable,
        [
            ("1000".to_owned(), true),
            ("2000".to_owned(), false),
            ("3000".to_owned(), false),
        ]
    );
}

#[test]
fn reactions_say_who_chose_each_emoji_this_account_first() {
    let mut message = message(1_000, false, Some("208@lid"));
    message.chat = ChatId::new("1203@g.us");
    let by = |emoji: &str, person: Option<&str>| Reaction {
        emoji: emoji.into(),
        by: person.map(ChatId::new),
    };
    let reactions = HashMap::from([(
        message.id.clone(),
        vec![
            by("😂", Some("309@lid")),
            by("👍", Some("410@lid")),
            by("👍", None),
        ],
    )]);
    let members = Members {
        names: Arc::new(HashMap::from([(
            ChatId::new("410@lid"),
            PersonName {
                saved: Some("Bruno Lima".into()),
                chosen: None,
            },
        )])),
        ..Members::default()
    };
    let chips: Vec<_> = items(
        &[message],
        &Addons {
            reactions: &reactions,
            votes: &HashMap::new(),
        },
        "",
        &members,
    )
    .into_iter()
    .filter_map(|item| match item {
        Item::Bubble(bubble) => Some(bubble.reactions),
        Item::Day(_) => None,
    })
    .flatten()
    .map(|chip| {
        let people: Vec<_> = chip.by.iter().map(|who| who.name.to_string()).collect();
        (chip.emoji.to_string(), people)
    })
    .collect();
    // This account's name is left to where it is drawn.
    assert_eq!(
        chips,
        [
            ("👍".into(), vec![String::new(), "Bruno Lima".into()]),
            ("😂".into(), vec!["309@lid".into()]),
        ]
    );
}

#[test]
fn a_message_of_many_lines_reads_on_one() {
    let mut message = message(0, true, None);
    message.text = Some("السطر الأول\n\nالسطر الثاني\r\n  end".to_owned());
    let shown = Summary::of(&message).read(|text| text);
    assert_eq!(shown, "السطر الأول السطر الثاني end");
    assert!(summary(&message).contains('\n'), "a reply keeps them");
}
