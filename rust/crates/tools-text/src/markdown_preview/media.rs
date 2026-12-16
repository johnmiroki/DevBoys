//! Markdig's media links: images that point at a known video host become an `<iframe>`, and
//! images whose file extension is audio or video become `<audio>` or `<video>`.

use super::attributes::{Attributes, escape_html};

const WIDTH: &str = "500";
const HEIGHT: &str = "281";

const MIME_TYPES: &[(&str, &str)] = &[
    (".3gp", "video/3gpp"),
    (".3g2", "video/3gpp2"),
    (".avi", "video/x-msvideo"),
    (".uvh", "video/vnd.dece.hd"),
    (".uvm", "video/vnd.dece.mobile"),
    (".uvu", "video/vnd.uvvu.mp4"),
    (".uvp", "video/vnd.dece.pd"),
    (".uvs", "video/vnd.dece.sd"),
    (".uvv", "video/vnd.dece.video"),
    (".fvt", "video/vnd.fvt"),
    (".f4v", "video/x-f4v"),
    (".flv", "video/x-flv"),
    (".fli", "video/x-fli"),
    (".h261", "video/h261"),
    (".h263", "video/h263"),
    (".h264", "video/h264"),
    (".jpm", "video/jpm"),
    (".jpgv", "video/jpeg"),
    (".m4v", "video/x-m4v"),
    (".asf", "video/x-ms-asf"),
    (".pyv", "video/vnd.ms-playready.media.pyv"),
    (".wm", "video/x-ms-wm"),
    (".wmx", "video/x-ms-wmx"),
    (".wmv", "video/x-ms-wmv"),
    (".wvx", "video/x-ms-wvx"),
    (".mj2", "video/mj2"),
    (".mxu", "video/vnd.mpegurl"),
    (".mpeg", "video/mpeg"),
    (".mp4", "video/mp4"),
    (".ogv", "video/ogg"),
    (".webm", "video/webm"),
    (".qt", "video/quicktime"),
    (".movie", "video/x-sgi-movie"),
    (".viv", "video/vnd.vivo"),
    (".adp", "audio/adpcm"),
    (".aac", "audio/x-aac"),
    (".aif", "audio/x-aiff"),
    (".uva", "audio/vnd.dece.audio"),
    (".eol", "audio/vnd.digital-winds"),
    (".dra", "audio/vnd.dra"),
    (".dts", "audio/vnd.dts"),
    (".dtshd", "audio/vnd.dts.hd"),
    (".rip", "audio/vnd.rip"),
    (".lvp", "audio/vnd.lucent.voice"),
    (".m3u", "audio/x-mpegurl"),
    (".pya", "audio/vnd.ms-playready.media.pya"),
    (".wma", "audio/x-ms-wma"),
    (".wax", "audio/x-ms-wax"),
    (".mid", "audio/midi"),
    (".mp3", "audio/mpeg"),
    (".mpga", "audio/mpeg"),
    (".mp4a", "audio/mp4"),
    (".ecelp4800", "audio/vnd.nuera.ecelp4800"),
    (".ecelp7470", "audio/vnd.nuera.ecelp7470"),
    (".ecelp9600", "audio/vnd.nuera.ecelp9600"),
    (".oga", "audio/ogg"),
    (".ogg", "audio/ogg"),
    (".weba", "audio/webm"),
    (".ram", "audio/x-pn-realaudio"),
    (".rmp", "audio/x-pn-realaudio-plugin"),
    (".au", "audio/basic"),
    (".wav", "audio/x-wav"),
];

struct Url<'a> {
    host: &'a str,
    /// The path without its leading `/`.
    path: &'a str,
    query: &'a str,
}

/// Splits an absolute URL. `None` for a relative one.
fn parse_absolute(url: &str) -> Option<Url<'_>> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = host.split(':').next().unwrap_or(host);
    let rest = &rest[authority_end..];
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
    let path = rest[..path_end].trim_start_matches('/');
    let query = rest[path_end..]
        .strip_prefix('?')
        .map_or("", |query| query.split('#').next().unwrap_or(""));
    Some(Url { host, path, query })
}

fn query_value<'a>(url: &Url<'a>, name: &str) -> Option<&'a str> {
    url.query
        .split('&')
        .find_map(|pair| pair.strip_prefix(name).and_then(|rest| rest.strip_prefix('=')))
}

fn youtube_embed(video: Option<&str>, start: Option<&str>) -> Option<String> {
    let video = video.filter(|video| !video.is_empty())?;
    let url = format!("https://www.youtube.com/embed/{video}");
    Some(match start.filter(|start| !start.is_empty()) {
        Some(start) => format!("{url}?start={start}"),
        None => url,
    })
}

/// The iframe address, class and whether it allows full screen, for a known video host.
fn iframe(original: &str, url: &Url) -> Option<(String, &'static str, bool)> {
    let host = url.host.to_ascii_lowercase();
    let last_segment = || url.path.rsplit('/').next().unwrap_or_default().to_string();
    if host.starts_with("www.youtube.com") {
        let path = url.path.to_ascii_lowercase();
        if path == "embed" || path.starts_with("embed/") {
            return Some((original.to_string(), "youtube", true));
        }
        if path != "watch" && !path.starts_with("watch/") {
            return None;
        }
        let embed = youtube_embed(query_value(url, "v"), query_value(url, "t"))?;
        return Some((embed, "youtube", true));
    }
    if host.starts_with("youtu.be") {
        return Some((youtube_embed(Some(url.path), query_value(url, "t"))?, "youtube", true));
    }
    if host.starts_with("vimeo.com") {
        return Some((
            format!("https://player.vimeo.com/video/{}", last_segment()),
            "vimeo",
            true,
        ));
    }
    if host.starts_with("music.yandex.ru") {
        let items: Vec<&str> = url.path.split('/').collect();
        return match items.as_slice() {
            ["album", album, "track", track, ..] => Some((
                format!("https://music.yandex.ru/iframe/#track/{track}/{album}/"),
                "yandex",
                false,
            )),
            _ => None,
        };
    }
    if host.starts_with("ok.ru") {
        return Some((
            format!("https://ok.ru/videoembed/{}", last_segment()),
            "odnoklassniki",
            true,
        ));
    }
    None
}

fn add(attributes: &mut Attributes, name: &str, value: &str) {
    if !attributes.properties.iter().any(|(existing, _)| existing == name) {
        attributes.properties.push((name.to_string(), Some(value.to_string())));
    }
}

fn escape_url(url: &str) -> String {
    let mut escaped = String::new();
    pulldown_cmark_escape::escape_href(&mut escaped, url).expect("writing to a string");
    escaped
}

/// The HTML Markdig renders for an image pointing at media, or `None` for a plain image.
pub(super) fn media_html(url: &str, attributes: Option<&Attributes>) -> Option<String> {
    let absolute = match url.strip_prefix("//") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_string(),
    };
    let parsed = parse_absolute(&absolute);
    let mut attributes = attributes.cloned().unwrap_or_default();

    if let Some(parsed) = &parsed
        && let Some((src, class, full_screen)) = iframe(&absolute, parsed)
    {
        add(&mut attributes, "width", WIDTH);
        add(&mut attributes, "height", HEIGHT);
        attributes.classes.push(class.to_string());
        add(&mut attributes, "frameborder", "0");
        if full_screen {
            add(&mut attributes, "allowfullscreen", "");
        }
        return Some(format!(
            "<iframe src=\"{}\"{}></iframe>",
            escape_url(&src),
            attributes.to_html()
        ));
    }

    let path = parsed.as_ref().map_or(url, |parsed| parsed.path);
    let extension = &path[path.rfind('.')?..];
    let (_, mime) = MIME_TYPES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(extension))?;
    let tag = if mime.starts_with("audio") { "audio" } else { "video" };
    add(&mut attributes, "width", WIDTH);
    if tag == "video" {
        add(&mut attributes, "height", HEIGHT);
    }
    add(&mut attributes, "controls", "");
    Some(format!(
        "<{tag}{}><source type=\"{mime}\" src=\"{}\"></source></{tag}>",
        attributes.to_html(),
        escape_html(url)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embeds_known_video_hosts() {
        for (url, expected) in [
            (
                "https://www.youtube.com/watch?v=mswPy5bt3TQ&t=100",
                "https://www.youtube.com/embed/mswPy5bt3TQ?start=100",
            ),
            (
                "https://youtu.be/mswPy5bt3TQ",
                "https://www.youtube.com/embed/mswPy5bt3TQ",
            ),
            ("https://vimeo.com/8607834", "https://player.vimeo.com/video/8607834"),
            (
                "https://ok.ru/video/26870090463",
                "https://ok.ru/videoembed/26870090463",
            ),
        ] {
            let html = media_html(url, None).unwrap();
            assert!(html.starts_with(&format!("<iframe src=\"{expected}\"")), "{html}");
        }
        assert_eq!(
            media_html("https://music.yandex.ru/album/411845/track/4402274", None).unwrap(),
            "<iframe src=\"https://music.yandex.ru/iframe/#track/4402274/411845/\" class=\"yandex\" width=\"500\" height=\"281\" frameborder=\"0\"></iframe>"
        );
    }

    #[test]
    fn plays_audio_and_video_files() {
        assert_eq!(
            media_html("https://sample.com/video.mp4", None).unwrap(),
            "<video width=\"500\" height=\"281\" controls=\"\"><source type=\"video/mp4\" src=\"https://sample.com/video.mp4\"></source></video>"
        );
        assert!(
            media_html("song.MP3", None)
                .unwrap()
                .starts_with("<audio width=\"500\" controls=\"\">")
        );
        assert_eq!(media_html("https://example.com/logo.png", None), None);
        assert_eq!(media_html("https://www.youtube.com/channel/x", None), None);
    }
}
