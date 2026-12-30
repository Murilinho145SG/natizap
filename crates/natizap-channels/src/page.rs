//! Pages of posts fetched, put together with the posts already shown.

use crate::store::Post;

/// Takes out of `posts` those from the first one on whose file cannot be
/// fetched, older than the `latest` page: "Earlier posts" then brings them
/// again, files and all.
pub(crate) fn drop_incomplete(posts: &mut Vec<Post>, latest: &[Post]) {
    let Some(oldest) = latest.iter().map(|post| post.server_id).min() else {
        return;
    };
    if let Some(first) = posts
        .iter()
        .position(|post| post.server_id < oldest && post.lacks_media())
    {
        posts.truncate(first);
    }
}

/// Adds `fetched` to `posts`, newest first, a post fetched again taking the
/// place of the one shown.
pub(crate) fn merge(posts: &mut Vec<Post>, fetched: Vec<Post>) {
    for post in fetched {
        match posts
            .iter_mut()
            .find(|shown| shown.server_id == post.server_id)
        {
            Some(shown) => *shown = post,
            None => posts.push(post),
        }
    }
    posts.sort_by_key(|post| std::cmp::Reverse(post.server_id));
}

#[cfg(test)]
mod tests {
    use natizap_protocol::ContentKind;

    use super::*;

    fn post(server_id: u64, text: &str) -> Post {
        Post {
            server_id,
            text: Some(text.into()),
            ..Post::default()
        }
    }

    #[test]
    fn posts_without_their_photo_are_asked_for_again() {
        let photo = |server_id| Post {
            kind: Some(ContentKind::Photo),
            ..post(server_id, "photo")
        };
        let mut posts = vec![
            post(9, "nine"),
            photo(8),
            post(5, "five"),
            photo(4),
            post(3, "three"),
        ];
        drop_incomplete(&mut posts, &[post(9, "nine"), photo(8)]);
        let left: Vec<_> = posts.iter().map(|post| post.server_id).collect();
        assert_eq!(left, [9, 8, 5]);
    }

    #[test]
    fn posts_fetched_again_replace_those_shown_newest_first() {
        let mut posts = vec![post(5, "old five"), post(3, "three")];
        merge(
            &mut posts,
            vec![post(6, "six"), post(5, "new five"), post(1, "one")],
        );
        let shown: Vec<_> = posts
            .iter()
            .filter_map(|post| post.text.as_deref())
            .collect();
        assert_eq!(shown, ["six", "new five", "three", "one"]);
    }
}
