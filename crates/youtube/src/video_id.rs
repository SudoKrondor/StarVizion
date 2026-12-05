//! Which video a pasted stream address points at.

/// The 11-character video id in any address a streamer is likely to paste: a watch page,
/// `youtu.be`, `/live/`, `/shorts/`, `/embed/`, YouTube Studio's `/video/<id>/livestreaming`, or a
/// bare id. `None` if there is none, for example a channel's address.
pub fn video_id(address: &str) -> Option<&str> {
    let address = address.trim();
    if is_video_id(address) {
        return Some(address);
    }
    query_video_id(address).or_else(|| path_video_id(address))
}

fn is_video_id(text: &str) -> bool {
    text.len() == 11
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// `?v=<id>` on a watch page.
fn query_video_id(address: &str) -> Option<&str> {
    let (_, query) = address.split_once('?')?;
    let query = query.split('#').next()?;
    query
        .split('&')
        .filter_map(|pair| pair.strip_prefix("v="))
        .find(|id| is_video_id(id))
}

/// The path segment after `live`, `video`, `shorts`, `embed` or the `youtu.be` host.
fn path_video_id(address: &str) -> Option<&str> {
    let path = address.split(['?', '#']).next()?;
    let segments: Vec<&str> = path.split('/').collect();
    segments.windows(2).find_map(|pair| {
        let marks_a_video = matches!(pair[0], "live" | "video" | "shorts" | "embed" | "youtu.be");
        (marks_a_video && is_video_id(pair[1])).then_some(pair[1])
    })
}

#[cfg(test)]
mod tests {
    use super::video_id;

    #[test]
    fn finds_the_video_id_in_every_address_form() {
        for address in [
            "dQw4w9WgXcQ",
            "  dQw4w9WgXcQ  ",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=10",
            "https://www.youtube.com/watch?feature=share&v=dQw4w9WgXcQ#t=1",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "https://www.youtube.com/live/dQw4w9WgXcQ?feature=share",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
            "https://studio.youtube.com/video/dQw4w9WgXcQ/livestreaming",
        ] {
            assert_eq!(video_id(address), Some("dQw4w9WgXcQ"), "{address}");
        }
    }

    #[test]
    fn finds_none_where_there_is_no_video() {
        for address in [
            "",
            "https://www.youtube.com/@SomeChannel",
            "https://www.youtube.com/watch?v=short",
            "https://www.youtube.com/live/not-eleven-chars-long",
        ] {
            assert_eq!(video_id(address), None, "{address}");
        }
    }
}
