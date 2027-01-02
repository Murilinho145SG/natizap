//! The message store's schema, as the migrations that build it.

/// Schema history: `MIGRATIONS[n]` upgrades a store from version `n` to
/// `n + 1`. Stores are migrated, never rebuilt: WhatsApp sends the history
/// only once, right after linking, so a dropped store cannot be refilled.
pub(super) const MIGRATIONS: &[&str] = &[
    "CREATE TABLE messages (
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        from_me INTEGER NOT NULL,
        sender TEXT,
        author TEXT,
        sent_at INTEGER NOT NULL,
        kind TEXT NOT NULL,
        text TEXT,
        edited INTEGER NOT NULL,
        deleted INTEGER NOT NULL,
        delivery TEXT NOT NULL,
        PRIMARY KEY (chat, id)
    );
    CREATE INDEX messages_by_time ON messages (chat, sent_at);",
    "ALTER TABLE messages ADD COLUMN quoted_id TEXT;
    ALTER TABLE messages ADD COLUMN quoted_sender TEXT;
    ALTER TABLE messages ADD COLUMN quoted_summary TEXT;",
    // `reactor` is empty for this account's own reaction.
    "CREATE TABLE reactions (
        message_id TEXT NOT NULL,
        reactor TEXT NOT NULL,
        emoji TEXT NOT NULL,
        PRIMARY KEY (message_id, reactor)
    );",
    "ALTER TABLE messages ADD COLUMN media_mime TEXT;
    ALTER TABLE messages ADD COLUMN media_name TEXT;
    ALTER TABLE messages ADD COLUMN media_size INTEGER;
    ALTER TABLE messages ADD COLUMN media_width INTEGER;
    ALTER TABLE messages ADD COLUMN media_height INTEGER;
    ALTER TABLE messages ADD COLUMN media_seconds INTEGER;
    ALTER TABLE messages ADD COLUMN media_thumbnail BLOB;
    ALTER TABLE messages ADD COLUMN media_direct_path TEXT;
    ALTER TABLE messages ADD COLUMN media_key BLOB;
    ALTER TABLE messages ADD COLUMN media_sha256 BLOB;
    ALTER TABLE messages ADD COLUMN media_enc_sha256 BLOB;
    ALTER TABLE messages ADD COLUMN media_file TEXT;",
    "ALTER TABLE messages ADD COLUMN media_waveform BLOB;",
    "ALTER TABLE messages ADD COLUMN media_poster TEXT;",
    "ALTER TABLE messages ADD COLUMN media_hd_thumbnail_path TEXT;
    ALTER TABLE messages ADD COLUMN media_hd_thumbnail_sha256 BLOB;
    ALTER TABLE messages ADD COLUMN media_hd_thumbnail_enc_sha256 BLOB;",
    "ALTER TABLE messages ADD COLUMN starred INTEGER NOT NULL DEFAULT 0;",
    "ALTER TABLE messages ADD COLUMN pinned_until INTEGER;",
    "ALTER TABLE messages ADD COLUMN sender_phone TEXT;",
    "ALTER TABLE messages ADD COLUMN extra TEXT;",
    "ALTER TABLE messages ADD COLUMN forwarding INTEGER;",
    "ALTER TABLE messages ADD COLUMN media_pages INTEGER;",
    // Stills taken before videos were turned upright show phone videos
    // sideways; forgetting them makes them again, upright.
    "UPDATE messages SET media_poster = NULL WHERE kind = 'Video';",
    "ALTER TABLE messages ADD COLUMN link_url TEXT;
     ALTER TABLE messages ADD COLUMN link_title TEXT;
     ALTER TABLE messages ADD COLUMN link_description TEXT;
     ALTER TABLE messages ADD COLUMN link_thumbnail BLOB;",
    // `voter` is empty for this account's own vote; `options` holds one
    // chosen option per line, none when the vote was taken back.
    "ALTER TABLE messages ADD COLUMN secret BLOB;
     CREATE TABLE votes (
        poll_id TEXT NOT NULL,
        voter TEXT NOT NULL,
        options TEXT NOT NULL,
        cast_at INTEGER NOT NULL,
        PRIMARY KEY (poll_id, voter)
    );",
    // A full-text index of every message's text, for search. Trigrams
    // find any run of three or more characters, mid-word and in any
    // language, folding case; the triggers keep it in step with every
    // write, edits and deletions included.
    "CREATE VIRTUAL TABLE messages_fts USING fts5(
        text, content = 'messages', content_rowid = 'rowid', tokenize = 'trigram'
     );
     CREATE TRIGGER messages_fts_insert AFTER INSERT ON messages BEGIN
        INSERT INTO messages_fts (rowid, text) VALUES (new.rowid, new.text);
     END;
     CREATE TRIGGER messages_fts_delete AFTER DELETE ON messages BEGIN
        INSERT INTO messages_fts (messages_fts, rowid, text)
            VALUES ('delete', old.rowid, old.text);
     END;
     CREATE TRIGGER messages_fts_update AFTER UPDATE OF text ON messages BEGIN
        INSERT INTO messages_fts (messages_fts, rowid, text)
            VALUES ('delete', old.rowid, old.text);
        INSERT INTO messages_fts (rowid, text) VALUES (new.rowid, new.text);
     END;
     INSERT INTO messages_fts (messages_fts) VALUES ('rebuild');",
    // Stars arrive with the account state, often before the history that
    // holds their messages: kept here, they reach a message once it is.
    "CREATE TABLE stars (id TEXT PRIMARY KEY, starred INTEGER NOT NULL);
     CREATE TRIGGER messages_star_kept AFTER INSERT ON messages
     WHEN EXISTS (SELECT 1 FROM stars WHERE id = new.id) BEGIN
        UPDATE messages SET starred = (SELECT starred FROM stars WHERE id = new.id)
            WHERE rowid = new.rowid;
     END;",
    // Calls that rang here were filed with the length WhatsApp sends when
    // one ends, in milliseconds, taken for seconds, as the call history
    // kept them (see natizap-calls' store, which makes the same repair on
    // the same grounds: over three hours, a length cannot be in seconds).
    // `extra` reads `call<TAB>1<TAB><outcome><TAB><length>`.
    "UPDATE messages SET extra =
        substr(extra, 1, 7 + instr(substr(extra, 8), char(9)))
        || ((CAST(substr(extra, 8 + instr(substr(extra, 8), char(9))) AS INTEGER) + 500) / 1000)
     WHERE extra LIKE 'call' || char(9) || '1' || char(9) || '%'
        AND CAST(substr(extra, 8 + instr(substr(extra, 8), char(9))) AS INTEGER) > 10800;",
    // What was written in a chat and not sent, so it outlives a restart.
    "CREATE TABLE drafts (chat TEXT PRIMARY KEY, text TEXT NOT NULL);",
    // Messages written to go out later, kept until they do.
    "CREATE TABLE scheduled (
        id TEXT PRIMARY KEY,
        chat TEXT NOT NULL,
        text TEXT NOT NULL,
        at INTEGER NOT NULL
    );",
    // Who got and who read each message this account sent, and when.
    "CREATE TABLE receipts (
        message_id TEXT NOT NULL,
        reader TEXT NOT NULL,
        delivered_at INTEGER,
        read_at INTEGER,
        PRIMARY KEY (message_id, reader)
    );",
    // Texts saved under a short word, typed after a slash.
    "CREATE TABLE quick_replies (word TEXT PRIMARY KEY, text TEXT NOT NULL);",
    // The search index takes in documents' file names too, so a file is
    // found by its name.
    "DROP TRIGGER messages_fts_insert;
     DROP TRIGGER messages_fts_delete;
     DROP TRIGGER messages_fts_update;
     DROP TABLE messages_fts;
     CREATE VIRTUAL TABLE messages_fts USING fts5(
        text, media_name, content = 'messages', content_rowid = 'rowid', tokenize = 'trigram'
     );
     CREATE TRIGGER messages_fts_insert AFTER INSERT ON messages BEGIN
        INSERT INTO messages_fts (rowid, text, media_name)
            VALUES (new.rowid, new.text, new.media_name);
     END;
     CREATE TRIGGER messages_fts_delete AFTER DELETE ON messages BEGIN
        INSERT INTO messages_fts (messages_fts, rowid, text, media_name)
            VALUES ('delete', old.rowid, old.text, old.media_name);
     END;
     CREATE TRIGGER messages_fts_update AFTER UPDATE OF text, media_name ON messages BEGIN
        INSERT INTO messages_fts (messages_fts, rowid, text, media_name)
            VALUES ('delete', old.rowid, old.text, old.media_name);
        INSERT INTO messages_fts (rowid, text, media_name)
            VALUES (new.rowid, new.text, new.media_name);
     END;
     INSERT INTO messages_fts (messages_fts) VALUES ('rebuild');",
    // What voice notes say, as the speech model heard them.
    "CREATE TABLE transcripts (message_id TEXT PRIMARY KEY, text TEXT NOT NULL);",
    // Messages the user asked to be reminded of, kept until it rings.
    "CREATE TABLE reminders (
        message_id TEXT PRIMARY KEY,
        chat TEXT NOT NULL,
        summary TEXT NOT NULL,
        at INTEGER NOT NULL
    );",
    // The words read in photos, folded to small letters without accents,
    // which is how they are looked up.
    "CREATE TABLE photo_text (message_id TEXT PRIMARY KEY, folded TEXT NOT NULL);",
    // Photos, videos and voice messages that open only once, and where
    // each stands (`ViewOnce::code`).
    "ALTER TABLE messages ADD COLUMN view_once INTEGER;",
    // Videos that play as GIFs, and the GIFs the user keeps among
    // favorites, on this computer alone, newest first.
    "ALTER TABLE messages ADD COLUMN media_gif INTEGER;
     CREATE TABLE gif_favorites (message_id TEXT PRIMARY KEY, at INTEGER NOT NULL);",
    // Video notes: short round videos, played inside a circle.
    "ALTER TABLE messages ADD COLUMN media_round INTEGER;",
    // A second search index, of the messages in Arabic alone, loosened as
    // search compares them: `messages_fts` matches letters exactly, and
    // Arabic is written with or without its marks. It keeps no text of its
    // own; `search::follow_arabic` keeps it in step.
    "CREATE VIRTUAL TABLE messages_arabic USING fts5(
        text, media_name, content = '', contentless_delete = 1, tokenize = 'trigram'
     );
     INSERT INTO messages_arabic (rowid, text, media_name)
        SELECT rowid, arabic(text), arabic(media_name) FROM messages
        WHERE arabic(text) IS NOT NULL OR arabic(media_name) IS NOT NULL;",
    // Receipts that came before their message were kept but never moved it
    // (see `receipts::catch_up`, which now does): those messages still
    // showed as only sent.
    "UPDATE messages SET delivery = 'delivered'
        WHERE from_me = 1 AND delivery = 'sent' AND EXISTS (
            SELECT 1 FROM receipts WHERE message_id = messages.id AND reader = messages.chat);
     UPDATE messages SET delivery = 'read'
        WHERE from_me = 1 AND delivery IN ('sent', 'delivered') AND id IN (
            SELECT message_id FROM receipts WHERE read_at IS NOT NULL);",
    // Orders messages of the same second before `rowid` does. The history
    // came newest first and was filed that way, so those of the same second
    // read backwards: they are told by their neighbours as filed, later ones
    // before or earlier ones after, and turned around.
    "ALTER TABLE messages ADD COLUMN turn INTEGER NOT NULL DEFAULT 0;
     WITH filed AS (
        SELECT chat, sent_at,
            lag(sent_at) OVER by_filing AS before, lead(sent_at) OVER by_filing AS after
        FROM messages WINDOW by_filing AS (PARTITION BY chat ORDER BY rowid)
     )
     UPDATE messages SET turn = -rowid WHERE (chat, sent_at) IN (
        SELECT chat, sent_at FROM filed GROUP BY chat, sent_at
        HAVING count(*) > 1
            AND total(before > sent_at OR after < sent_at) > 0
            AND total(before < sent_at OR after > sent_at) = 0
     );",
    // The message a better copy of the photo or video came in.
    "ALTER TABLE messages ADD COLUMN media_copy_id TEXT;",
    // What stays readable of messages deleted for everyone and of edited
    // ones, when the user asks for it. `versions` counts those kept.
    "ALTER TABLE messages ADD COLUMN revoked INTEGER NOT NULL DEFAULT 0;
     ALTER TABLE messages ADD COLUMN edited_at INTEGER;
     ALTER TABLE messages ADD COLUMN versions INTEGER NOT NULL DEFAULT 0;
     CREATE TABLE versions (
        chat TEXT NOT NULL,
        id TEXT NOT NULL,
        text TEXT NOT NULL,
        written_at INTEGER NOT NULL
     );
     CREATE INDEX versions_by_message ON versions (chat, id);",
    // The tags members of groups set for themselves, by each address they
    // are known under; empty once cleared.
    "CREATE TABLE member_tags (
        chat TEXT NOT NULL,
        person TEXT NOT NULL,
        tag TEXT NOT NULL,
        set_at INTEGER NOT NULL,
        PRIMARY KEY (chat, person)
     );",
    // When a message was pinned, to tell the last pinned from those before;
    // unknown for the ones pinned earlier.
    "ALTER TABLE messages ADD COLUMN pinned_at INTEGER;",
];
