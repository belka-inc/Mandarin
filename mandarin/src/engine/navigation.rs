//! Page navigation for Mandarin: URL normalization, link resolution, page
//! fetching and charset decoding.
//!
//! Fetching is blocking (`rsurl`); the engine runs it on a background thread and
//! delivers results back as event-loop user events. Everything here is free of
//! UI state, so the URL and decoding rules are unit-tested directly.

use std::sync::Mutex;
use std::time::Duration;

/// Internal pages.
pub const NEW_TAB_URL: &str = "mandarin://newtab";
pub const TESTS_URL: &str = "mandarin://tests";
/// Form action intercepted by the engine: `mandarin://search?q=...` either
/// navigates to the address when the query looks like one, or searches for it.
pub const SEARCH_ACTION: &str = "mandarin://search";
pub const HOME_URL: &str = NEW_TAB_URL;

/// JavaScript-free results page (renders in engines without scripting).
pub const SEARCH_ENGINE: &str = "https://lite.duckduckgo.com/lite/";
pub const FALLBACK_SEARCH_ENGINE: &str = "https://ru.wikipedia.org/w/api.php";

const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);

/// One process-wide cookie jar, so sessions (and form posts protected by a
/// cookie set on the earlier GET) survive across navigations.
static COOKIES: Mutex<Option<rsurl::CookieJar>> = Mutex::new(None);

/// A fetched, decoded page ready to be handed to the HTML parser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageData {
    /// Effective URL (after redirects).
    pub url: String,
    pub status: u16,
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavError {
    /// Transport failure, bad URL, missing local file, ...
    Transport(String),
    /// The server answered with an error status (4xx/5xx).
    Status(u16),
}

impl NavError {
    /// A user-facing Russian message for the error page.
    pub fn message(&self) -> String {
        match self {
            NavError::Transport(detail) => detail.clone(),
            NavError::Status(status) => format!("Сервер ответил HTTP {status}."),
        }
    }
}

/// Fetch `url` (GET, or POST with the urlencoded `post` body) and decode it.
/// `file://` URLs are read from disk.
pub fn fetch(url: &str, post: Option<&str>) -> Result<PageData, NavError> {
    if let Some(path) = url.strip_prefix("file://") {
        let path =
            if cfg!(windows) && path.starts_with('/') && path.as_bytes().get(2) == Some(&b':') {
                &path[1..]
            } else {
                path
            };
        let bytes = std::fs::read(path).map_err(|error| {
            NavError::Transport(format!("Не удалось открыть файл {path}: {error}"))
        })?;
        return Ok(PageData {
            url: url.to_string(),
            status: 200,
            html: html_from_body(&bytes, ""),
        });
    }

    let request = build_request(&encode_request_url(url), post)?;

    let response = {
        let mut cookies = COOKIES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let jar = cookies.get_or_insert_with(rsurl::CookieJar::new);

        request.send_with_jar(jar).map_err(|error| {
            NavError::Transport(format!("Не удалось подключиться к {url}: {error}"))
        })?
    };

    if response.status >= 400 {
        return Err(NavError::Status(response.status));
    }

    let content_type = header(&response, "content-type");
    let html = html_from_body(&response.body, &content_type);
    if is_bot_challenge(&html) {
        return Err(NavError::Transport(String::from(
            "Поисковик/сайт запросил JS-проверку (CAPTCHA / anomaly.js).",
        )));
    }
    let final_url = if response.final_url.is_empty() {
        url.to_string()
    } else {
        response.final_url.clone()
    };

    Ok(PageData {
        url: final_url,
        status: response.status,
        html,
    })
}

pub fn is_bot_challenge(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("anomaly.js")
        || lower.contains("id=\"challenge-form\"")
        || lower.contains("cc=botnet")
        || lower.contains("cf-browser-verification")
}

fn build_request(url: &str, post: Option<&str>) -> Result<rsurl::Request, NavError> {
    let invalid =
        |error: rsurl::Error| NavError::Transport(format!("Неверный адрес {url}: {error}"));

    let request = match post {
        Some(body) => rsurl::Request::new("POST", url)
            .map_err(invalid)?
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body.as_bytes().to_vec()),
        None => rsurl::Request::get(url).map_err(invalid)?,
    };

    // rsurl ищет сертификаты только по Unix-путям, поэтому в Windows даём свои.
    let request = match windows_ca_bundle() {
        Some(path) => request.ca_bundle(path),
        None => request,
    };

    Ok(request
        .header("user-agent", USER_AGENT)
        .header(
            "accept",
            "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5",
        )
        .header("accept-language", "ru,en;q=0.8")
        .follow_redirects(true)
        .max_time(FETCH_TIMEOUT))
}

/// PEM file with the Mozilla roots, written once per run (Windows only).
fn windows_ca_bundle() -> Option<&'static str> {
    static PATH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

    PATH.get_or_init(|| {
        if !cfg!(windows) {
            return None;
        }

        const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut pem = String::new();

        for cert in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
            pem.push_str("-----BEGIN CERTIFICATE-----\n");
            // 48 input bytes make one 64-character PEM line.
            for line in cert.as_ref().chunks(48) {
                for part in line.chunks(3) {
                    let byte = |i: usize| u32::from(part.get(i).copied().unwrap_or(0));
                    let n = byte(0) << 16 | byte(1) << 8 | byte(2);
                    for i in 0..4 {
                        pem.push(if i <= part.len() {
                            ABC[(n >> (18 - 6 * i) & 63) as usize] as char
                        } else {
                            '='
                        });
                    }
                }
                pem.push('\n');
            }
            pem.push_str("-----END CERTIFICATE-----\n");
        }

        let path = std::env::temp_dir().join(format!("mandarin-roots-{}.pem", std::process::id()));
        std::fs::write(&path, pem).ok()?;
        path.to_str().map(String::from)
    })
    .as_deref()
}

fn header(response: &rsurl::Response, name: &str) -> String {
    response
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim().to_string())
        .unwrap_or_default()
}

/// HTML documents pass through; other text-ish bodies (plain text, JSON, ...)
/// are shown inside a `<pre>` page so the user sees what the server sent.
fn html_from_body(bytes: &[u8], content_type: &str) -> String {
    let kind = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if kind.starts_with("image/") {
        let mime = html_escape(&kind);

        return format!(
            "<!DOCTYPE html>\
            <html lang=\"ru\">\
            <head>\
            <meta charset=\"utf-8\">\
            <title>Изображение</title>\
            <style>\
            html,body{{background-color:#141418;}}\
            body{{margin:0;padding:48px;color:#e6e6ec;}}\
            h1{{font-size:26px;color:#ff8800;}}\
            p{{font-size:15px;color:#a0a0ac;}}\
            </style>\
            </head>\
            <body>\
            <h1>Изображение</h1>\
            <p>Формат: {mime}</p>\
            <p>Размер: {} байт</p>\
            <p>Просмотр отдельных изображений пока не реализован.</p>\
            </body>\
            </html>",
            bytes.len()
        );
    }

    let is_html = kind.is_empty() || matches!(kind.as_str(), "text/html" | "application/xhtml+xml");

    let is_text = kind.starts_with("text/")
        || kind.ends_with("+json")
        || kind.ends_with("+xml")
        || matches!(
            kind.as_str(),
            "application/json"
                | "application/xml"
                | "application/javascript"
                | "application/x-javascript"
        );

    if !is_html && !is_text {
        let mime = html_escape(&kind);

        return format!(
            "<!DOCTYPE html>\
            <html lang=\"ru\">\
            <head>\
            <meta charset=\"utf-8\">\
            <title>Неподдерживаемый формат</title>\
            <style>\
            html,body{{background-color:#141418;}}\
            body{{margin:0;padding:48px;color:#e6e6ec;}}\
            h1{{font-size:26px;color:#ff8800;}}\
            </style>\
            </head>\
            <body>\
            <h1>Неподдерживаемый формат</h1>\
            <p>Тип содержимого: {mime}</p>\
            <p>Размер: {} байт</p>\
            </body>\
            </html>",
            bytes.len()
        );
    }

    let text = decode_body(bytes, content_type);

    if is_html {
        return text;
    }

    format!(
        "<!DOCTYPE html>\
        <html lang=\"ru\">\
        <head>\
        <meta charset=\"utf-8\">\
        <title>{}</title>\
        <style>\
        html,body{{background-color:#101014;}}\
        body{{margin:0;padding:24px;color:#e6e6ec;}}\
        pre{{white-space:pre-wrap;font-family:monospace;font-size:14px;}}\
        </style>\
        </head>\
        <body>\
        <pre>{}</pre>\
        </body>\
        </html>",
        html_escape(&kind),
        html_escape(&text)
    )
}

/// Decode a response body: the `Content-Type` charset wins, then a `<meta
/// charset>` sniff of the first 4 KiB, then UTF-8.
pub fn decode_body(bytes: &[u8], content_type: &str) -> String {
    let charset = header_charset(content_type).or_else(|| meta_charset(bytes));
    decode_charset(bytes, charset.as_deref())
}

fn header_charset(content_type: &str) -> Option<String> {
    let lower = content_type.to_ascii_lowercase();
    let index = lower.find("charset=")?;
    let rest = content_type[index + "charset=".len()..].trim_start();
    let rest = rest.trim_start_matches(['"', '\'']);
    let end = rest
        .find(|c: char| c == '"' || c == '\'' || c == ';' || c.is_whitespace())
        .unwrap_or(rest.len());
    let name = rest[..end].trim().to_string();
    (!name.is_empty()).then_some(name)
}

fn meta_charset(bytes: &[u8]) -> Option<String> {
    let head = &bytes[..bytes.len().min(4096)];
    let text = String::from_utf8_lossy(head).to_ascii_lowercase();
    let index = text.find("charset=")?;
    let rest = text[index + "charset=".len()..].trim_start_matches(['"', '\'']);
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| rest[..end].to_string())
}

/// Decode `bytes` with a known charset name. Unknown charsets fall back to
/// UTF-8 (lossy), which is the web default.
pub fn decode_charset(bytes: &[u8], charset: Option<&str>) -> String {
    let name = charset.map(|c| c.trim().to_ascii_lowercase());

    match name.as_deref() {
        Some("windows-1251" | "cp1251" | "x-cp1251" | "win-1251") => {
            decode_single_byte(bytes, cp1251)
        }
        Some(
            "windows-1252" | "cp1252" | "x-cp1252" | "iso-8859-1" | "iso8859-1" | "latin1"
            | "latin-1" | "us-ascii" | "ascii",
        ) => decode_single_byte(bytes, cp1252),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Decode bytes as a legacy single-byte charset. Valid UTF-8 multi-byte
/// sequences are still accepted verbatim, so pages that mix encodings do not
/// turn into mojibake.
fn decode_single_byte(bytes: &[u8], map: fn(u8) -> char) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        let byte = bytes[index];

        if byte < 0x80 {
            out.push(byte as char);
            index += 1;
            continue;
        }

        let width = utf8_width(byte);

        if width > 1 && index + width <= bytes.len() {
            if let Ok(slice) = std::str::from_utf8(&bytes[index..index + width]) {
                out.push_str(slice);
                index += width;
                continue;
            }
        }

        out.push(map(byte));
        index += 1;
    }

    out
}

fn utf8_width(byte: u8) -> usize {
    match byte {
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => 1,
    }
}

/// Windows-1251 high half (0x80..=0xBF; 0xC0..=0xFF map to U+0410..=U+044F).
const CP1251_LOW: [u32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409, 0x2039,
    0x040A, 0x040C, 0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x0098, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F, 0x00A0, 0x040E, 0x045E, 0x0408,
    0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7, 0x0451, 0x2116, 0x0454, 0x00BB,
    0x0458, 0x0405, 0x0455, 0x0457,
];

/// Windows-1252 high half (0x80..=0x9F; 0xA0..=0xFF map to U+00A0..=U+00FF).
const CP1252_LOW: [u32; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

fn cp1251(byte: u8) -> char {
    let code = match byte {
        0x80..=0xBF => CP1251_LOW[(byte - 0x80) as usize],
        _ => 0x0410 + (byte as u32 - 0xC0),
    };
    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
}

fn cp1252(byte: u8) -> char {
    let code = match byte {
        0x80..=0x9F => CP1252_LOW[(byte - 0x80) as usize],
        _ => byte as u32,
    };
    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// What the user typed into the omnibox or the home-page search field: an
/// internal page, an absolute URL, a bare host name, or a search query.
/// Returns `None` for blank input.
pub fn normalize_input(raw: &str) -> Option<String> {
    let text = raw.trim();

    if text.is_empty() {
        return None;
    }

    if text.starts_with(SEARCH_ACTION) {
        return Some(text.to_string());
    }

    if let Some((scheme, rest)) = text.split_once("://") {
        let valid = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && !rest.is_empty()
            && !text.chars().any(char::is_whitespace);

        return Some(if valid {
            text.to_string()
        } else {
            search_url(text)
        });
    }

    if !text.chars().any(char::is_whitespace) && looks_like_host(text) {
        let scheme = if is_plain_http(text) { "http" } else { "https" };
        return Some(format!("{scheme}://{text}"));
    }

    Some(search_url(text))
}

pub fn search_url(query: &str) -> String {
    format!("{SEARCH_ENGINE}?q={}", form_encode(query))
}

/// `host[:port][/path]` detection for bare omnibox input.
fn looks_like_host(text: &str) -> bool {
    let host = text.split(['/', '?', '#']).next().unwrap_or("");

    if host.is_empty() {
        return false;
    }

    if host.eq_ignore_ascii_case("localhost") || host.to_ascii_lowercase().starts_with("localhost:")
    {
        return true;
    }

    let (name, port) = match host.rfind(':') {
        Some(index) if !host.starts_with('[') => (&host[..index], Some(&host[index + 1..])),
        _ => (host, None),
    };

    if let Some(port) = port {
        if port.is_empty() || !port.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
    }

    if name.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }

    if name.starts_with('[') && name.ends_with(']') {
        return true;
    }

    let Some((label, tld)) = name.rsplit_once('.') else {
        return false;
    };

    !label.is_empty()
        && tld.len() >= 2
        && tld.chars().all(|c| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

/// Loopback / literal IP / `.local` hosts are tried over plain HTTP.
fn is_plain_http(text: &str) -> bool {
    let host = text.split(['/', '?', ':']).next().unwrap_or("");
    let lower = host.to_ascii_lowercase();
    lower == "localhost" || lower.ends_with(".local") || lower.parse::<std::net::Ipv4Addr>().is_ok()
}

fn normalize_path(path: &str) -> String {
    let (path, suffix) = match path.find(['?', '#']) {
        Some(index) => (&path[..index], &path[index..]),
        None => (path, ""),
    };

    let trailing_slash = path.ends_with("/.") || path.ends_with("/..");

    let path = path.strip_prefix('/').unwrap_or(path);

    let mut segments: Vec<&str> = Vec::new();

    for segment in path.split('/') {
        match segment {
            "." => {}

            ".." => {
                segments.pop();
            }

            other => {
                segments.push(other);
            }
        }
    }

    if trailing_slash {
        segments.push("");
    }

    let mut result = String::with_capacity(path.len() + suffix.len() + 1);

    result.push('/');
    result.push_str(&segments.join("/"));
    result.push_str(suffix);

    result
}

/// Resolve a link target against the current page URL: absolute URLs pass
/// through, `//host` inherits the scheme, `/path`, `?query` and relative paths
/// are joined to the base. Fragments (`#id`) are returned unchanged.
pub fn resolve_href(base: &str, href: &str) -> String {
    let href = href.trim();

    if href.is_empty() {
        return base.to_string();
    }

    if href.starts_with('#') {
        return href.to_string();
    }

    if href.starts_with("//") {
        let scheme = base.split_once("://").map_or("https", |(scheme, _)| scheme);

        return format!("{scheme}:{href}");
    }

    if let Some(colon) = href.find(':') {
        let scheme = &href[..colon];

        if scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return href.to_string();
        }
    }

    let Some((scheme, rest)) = base.split_once("://") else {
        return href.to_string();
    };

    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(index) => (&rest[..index], &rest[index..]),
        None => (rest, "/"),
    };

    let clean = path
        .split(['?', '#'])
        .next()
        .filter(|path| !path.is_empty())
        .unwrap_or("/");

    if href.starts_with('/') {
        return format!("{scheme}://{authority}{}", normalize_path(href));
    }

    if href.starts_with('?') {
        return format!("{scheme}://{authority}{clean}{href}");
    }

    let directory = match clean.rfind('/') {
        Some(index) => &clean[..=index],
        None => "/",
    };

    let joined = format!("{directory}{href}");

    format!("{scheme}://{authority}{}", normalize_path(&joined))
}

/// The `q` value of a `mandarin://search?q=...` URL (`None` for other URLs).
pub fn search_query(url: &str) -> Option<String> {
    let query = url.strip_prefix(SEARCH_ACTION)?.strip_prefix('?')?;

    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if key == "q" {
            return Some(form_decode(value));
        }
    }

    Some(String::new())
}

/// Percent-encode a URL for the wire: non-ASCII and unsafe bytes in the path,
/// query and fragment become `%XX` (UTF-8). The authority is left alone so the
/// IDN layer can still punycode Unicode host names.
pub fn encode_request_url(url: &str) -> String {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return url.to_string();
    }

    let Some(scheme_end) = url.find("://") else {
        return url.to_string();
    };
    let rest = &url[scheme_end + 3..];
    let split = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(split);

    let mut out = String::with_capacity(url.len() + 16);
    out.push_str(&url[..scheme_end + 3]);
    out.push_str(authority);
    out.push_str(&encode_component(tail));
    out
}

fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for &byte in text.as_bytes() {
        if byte <= 0x20
            || byte >= 0x7F
            || matches!(
                byte,
                b'"' | b'<' | b'>' | b'`' | b'\\' | b'{' | b'}' | b'|' | b'^'
            )
        {
            out.push_str(&format!("%{byte:02X}"));
        } else {
            out.push(byte as char);
        }
    }

    out
}

/// Human-readable form of a URL for the address bar: percent-encoded UTF-8
/// runs (e.g. Cyrillic paths) are decoded back into text. Other escapes stay.
pub fn pretty_url(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else {
        return url.to_string();
    };
    let rest = &url[scheme_end + 3..];
    let split = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(split);

    format!(
        "{}://{}{}",
        &url[..scheme_end],
        authority,
        decode_utf8_runs(tail)
    )
}

fn decode_utf8_runs(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) =
                (hex_digit(bytes[index + 1]), hex_digit(bytes[index + 2]))
            {
                let lead = high * 16 + low;
                let width = match lead {
                    0xC2..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF4 => 4,
                    _ => 0,
                };

                if width > 0 {
                    let mut sequence = Vec::with_capacity(width);
                    let mut cursor = index;

                    for _ in 0..width {
                        if cursor + 2 < bytes.len() && bytes[cursor] == b'%' {
                            if let (Some(h), Some(l)) =
                                (hex_digit(bytes[cursor + 1]), hex_digit(bytes[cursor + 2]))
                            {
                                sequence.push(h * 16 + l);
                                cursor += 3;
                                continue;
                            }
                        }
                        sequence.clear();
                        break;
                    }

                    if let Ok(decoded) = std::str::from_utf8(&sequence) {
                        if !decoded.is_empty() {
                            out.push_str(decoded);
                            index = cursor;
                            continue;
                        }
                    }
                }
            }
        }

        let ch = text[index..].chars().next().unwrap_or('\u{FFFD}');
        out.push(ch);
        index += ch.len_utf8();
    }

    out
}

fn hex_digit(byte: u8) -> Option<u8> {
    (byte as char).to_digit(16).map(|digit| digit as u8)
}

/// `application/x-www-form-urlencoded` encoding (spaces as `+`).
pub fn form_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }

    out
}

/// Inverse of [`form_encode`] (`+` as space, `%XX` bytes as UTF-8).
pub fn form_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3])
                    .ok()
                    .and_then(|hex| u8::from_str_radix(hex, 16).ok());
                match hex {
                    Some(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    None => {
                        out.push(b'%');
                        index += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

/// Minimal HTML escaping for text and attribute values.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }

    out
}

/// The canvas color of a page: the `background`/`background-color` declared for
/// `html` (else `body`) in `<style>` blocks or inline styles, as `0xRRGGBB`.
/// Only plain opaque colors are recognized; functions like `light-dark()` or
/// gradients are ignored.
pub fn page_background(html: &str) -> Option<u32> {
    let lower = html.to_ascii_lowercase();
    let mut html_bg = None;
    let mut body_bg = None;
    let mut position = 0;

    while let Some(start) = lower[position..].find("<style") {
        let start = position + start;

        let Some(open_end) = lower[start..].find('>').map(|index| start + index + 1) else {
            break;
        };
        let Some(close) = lower[open_end..].find("</style") else {
            break;
        };

        let css = &html[open_end..open_end + close];
        position = open_end + close + 7;

        for (selector, declarations) in css_rules(css) {
            let Some(color) = declarations_background(declarations.as_str()) else {
                continue;
            };

            for part in selector.split(',') {
                let part = part.trim();

                if part.eq_ignore_ascii_case("html") {
                    html_bg = color;
                } else if part.eq_ignore_ascii_case("body") {
                    body_bg = color;
                }
            }
        }
    }

    if let Some(style) = tag_style_attribute(&lower, html, "html") {
        if let Some(color) = declarations_background(&style) {
            html_bg = color;
        }
    }

    if let Some(style) = tag_style_attribute(&lower, html, "body") {
        if let Some(color) = declarations_background(&style) {
            body_bg = color;
        }
    }

    html_bg.or(body_bg)
}

/// Naive top-level rule splitter: `selector { declarations }` pairs. Comments
/// are stripped; at-rules (nested blocks) are skipped.
fn css_rules(css: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut rest = css;

    loop {
        while let Some(comment) = rest.find("/*") {
            match rest[comment..].find("*/") {
                Some(end) => rest = &rest[comment + end + 2..],
                None => return out,
            }
        }

        let Some(open) = rest.find('{') else {
            return out;
        };

        let selector = rest[..open].trim().to_string();
        let mut depth = 0usize;
        let mut close = None;

        for (index, c) in rest[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + index);
                        break;
                    }
                }
                _ => {}
            }
        }

        let Some(close) = close else {
            return out;
        };

        if !selector.starts_with('@') && !selector.is_empty() {
            out.push((selector, rest[open + 1..close].to_string()));
        }

        rest = &rest[close + 1..];
    }
}

/// The `style` attribute of the first `<html>`/`<body>` start tag, if any.
fn tag_style_attribute(lower: &str, html: &str, tag: &str) -> Option<String> {
    let needle = format!("<{tag}");
    let mut position = 0;

    while let Some(found) = lower[position..].find(&needle) {
        let after = position + found + needle.len();

        match lower.as_bytes().get(after) {
            Some(b' ' | b'\t' | b'\n' | b'\r' | b'>') => {
                let end = lower[after..]
                    .find('>')
                    .map_or(lower.len(), |index| after + index);
                let tag_lower = &lower[after..end];
                let tag_text = &html[after..end];

                let mut search = 0;

                while let Some(attr) = tag_lower[search..].find("style") {
                    let attr_start = search + attr;
                    let before_ok = attr_start == 0
                        || tag_lower.as_bytes()[attr_start - 1].is_ascii_whitespace();
                    let rest = tag_text[attr_start + 5..].trim_start();

                    if let Some(value) = before_ok.then_some(rest).and_then(|r| r.strip_prefix('='))
                    {
                        let value = value.trim_start();
                        let quote = value.chars().next()?;

                        if quote == '"' || quote == '\'' {
                            let end_quote = value[1..].find(quote)?;
                            return Some(value[1..1 + end_quote].to_string());
                        }

                        let end_value = value
                            .find(|c: char| c.is_whitespace())
                            .unwrap_or(value.len());
                        return Some(value[..end_value].to_string());
                    }

                    search = attr_start + 5;
                }

                return None;
            }
            _ => position = after,
        }
    }

    None
}

/// The last background color declared in a declaration block. `None` means
/// nothing relevant was declared; `Some(None)` means it was reset with
/// `transparent`/`none`.
fn declarations_background(declarations: &str) -> Option<Option<u32>> {
    let mut result = None;

    for declaration in declarations.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };

        let name = name.trim().to_ascii_lowercase();

        if name != "background" && name != "background-color" {
            continue;
        }

        for token in value_tokens(value) {
            let token = token.trim_end_matches(',').to_ascii_lowercase();

            if matches!(
                token.as_str(),
                "transparent" | "none" | "initial" | "inherit"
            ) {
                result = Some(None);
                break;
            }

            if let Some(color) = parse_color(&token) {
                result = Some(Some(color));
                break;
            }
        }
    }

    result
}

/// Whitespace split that keeps function arguments together, so
/// `rgb(20, 20, 24)` stays one token.
fn value_tokens(value: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }

        if c.is_whitespace() && depth == 0 {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(c);
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

/// Parse a CSS color token (`#rgb`, `#rrggbb`, `rgb()`, `rgba()` with full
/// alpha, a few named colors). Returns `None` for anything else.
fn parse_color(token: &str) -> Option<u32> {
    if let Some(hex) = token.strip_prefix('#') {
        let digits: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;

        return match digits.as_slice() {
            [r, g, b] => Some((r * 17) << 16 | (g * 17) << 8 | (b * 17)),
            [r1, r2, g1, g2, b1, b2] => {
                Some((r1 * 16 + r2) << 16 | (g1 * 16 + g2) << 8 | (b1 * 16 + b2))
            }
            [r1, r2, g1, g2, b1, b2, a1, a2] => {
                let alpha = a1 * 16 + a2;
                (alpha == 0xFF)
                    .then_some((r1 * 16 + r2) << 16 | (g1 * 16 + g2) << 8 | (b1 * 16 + b2))
            }
            _ => None,
        };
    }

    if let Some(args) = token
        .strip_prefix("rgb(")
        .or_else(|| token.strip_prefix("rgba("))
    {
        let args = args.trim_end_matches(')');
        let parts: Vec<&str> = args.split(',').map(str::trim).collect();

        if parts.len() != 3 && parts.len() != 4 {
            return None;
        }

        let channel = |part: &str| -> Option<u32> {
            if let Some(percent) = part.strip_suffix('%') {
                let value: f32 = percent.parse().ok()?;
                Some((value.clamp(0.0, 100.0) / 100.0 * 255.0).round() as u32)
            } else {
                let value: f32 = part.parse().ok()?;
                Some(value.clamp(0.0, 255.0).round() as u32)
            }
        };

        let r = channel(parts[0])?;
        let g = channel(parts[1])?;
        let b = channel(parts[2])?;

        if let Some(alpha) = parts.get(3) {
            let alpha: f32 = alpha.parse().ok()?;
            if alpha < 1.0 {
                return None;
            }
        }

        return Some(r << 16 | g << 8 | b);
    }

    let named = match token {
        "white" => 0xFFFFFF,
        "black" => 0x000000,
        "silver" => 0xC0C0C0,
        "gray" | "grey" => 0x808080,
        "red" => 0xFF0000,
        "maroon" => 0x800000,
        "yellow" => 0xFFFF00,
        "olive" => 0x808000,
        "lime" => 0x00FF00,
        "green" => 0x008000,
        "aqua" | "cyan" => 0x00FFFF,
        "blue" => 0x0000FF,
        "navy" => 0x000080,
        "fuchsia" | "magenta" => 0xFF00FF,
        "purple" => 0x800080,
        "teal" => 0x008080,
        "orange" => 0xFFA500,
        _ => return None,
    };

    Some(named)
}

/// The built-in error page shown when a navigation fails.
pub fn error_page(url: &str, message: &str) -> String {
    let url = html_escape(url);
    let message = html_escape(message);

    format!(
        "<!DOCTYPE html><html lang=\"ru\"><head><meta charset=\"utf-8\">\
<title>Не удалось загрузить страницу</title>\
<style>\
html,body{{background-color:#101014;}}body{{margin:0;padding:0;color:#f2f2f6;font-family:sans-serif;}}\
.wrap{{padding-top:110px;text-align:center;}}\
.code{{color:#ff8800;font-size:56px;font-weight:bold;letter-spacing:2px;}}\
h1{{font-size:24px;margin-top:10px;}}\
.url{{color:#9a9aa6;font-size:15px;margin-top:10px;}}\
.msg{{color:#7c7c8a;font-size:14px;margin-top:14px;}}\
.actions{{margin-top:32px;text-align:center;}}\
.btn{{display:inline-block;background-color:#ff8800;color:#1a1000;font-weight:bold;border-radius:22px;padding:12px 24px;margin:0 6px;text-decoration:none;font-size:15px;}}\
.ghost{{background-color:#1c1c22;color:#e6e6ec;}}\
</style></head><body><div class=\"wrap\">\
<div class=\"code\">:(</div><h1>Страница недоступна</h1>\
<div class=\"url\">{url}</div><div class=\"msg\">{message}</div>\
<div class=\"actions\"><a class=\"btn\" href=\"{url}\">Повторить</a>\
<a class=\"btn ghost\" href=\"{HOME_URL}\">На главную</a></div>\
</div></body></html>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_input_is_ignored() {
        assert_eq!(normalize_input("   "), None);
        assert_eq!(normalize_input(""), None);
    }

    #[test]
    fn bare_host_becomes_https() {
        assert_eq!(
            normalize_input("rust-lang.org"),
            Some("https://rust-lang.org".to_string())
        );
        assert_eq!(
            normalize_input("example.com/a/b?q=1"),
            Some("https://example.com/a/b?q=1".to_string())
        );
    }

    #[test]
    fn local_and_ip_hosts_use_http() {
        assert_eq!(
            normalize_input("localhost:8080"),
            Some("http://localhost:8080".to_string())
        );
        assert_eq!(
            normalize_input("192.168.0.1"),
            Some("http://192.168.0.1".to_string())
        );
    }

    #[test]
    fn absolute_urls_pass_through() {
        assert_eq!(
            normalize_input("https://example.com/x"),
            Some("https://example.com/x".to_string())
        );
        assert_eq!(
            normalize_input("mandarin://tests"),
            Some("mandarin://tests".to_string())
        );
    }

    #[test]
    fn queries_are_searched() {
        assert_eq!(
            normalize_input("rust язык"),
            Some("https://lite.duckduckgo.com/lite/?q=rust+%D1%8F%D0%B7%D1%8B%D0%BA".to_string())
        );
        // A single word without a dot is a query, not a host.
        assert_eq!(
            normalize_input("mandarin"),
            Some("https://lite.duckduckgo.com/lite/?q=mandarin".to_string())
        );
    }

    #[test]
    fn search_action_extracts_query() {
        assert_eq!(
            search_query("mandarin://search?q=rust+lang"),
            Some("rust lang".to_string())
        );
        assert_eq!(search_query("https://example.com"), None);
    }

    #[test]
    fn href_resolution() {
        let base = "https://example.com/a/b.html?x=1";
        assert_eq!(resolve_href(base, "c.html"), "https://example.com/a/c.html");
        assert_eq!(resolve_href(base, "/x"), "https://example.com/x");
        assert_eq!(
            resolve_href(base, "?q=2"),
            "https://example.com/a/b.html?q=2"
        );
        assert_eq!(
            resolve_href(base, "//cdn.example.org/x"),
            "https://cdn.example.org/x"
        );
        assert_eq!(resolve_href(base, "#top"), "#top");
        assert_eq!(resolve_href(base, "mailto:a@b.c"), "mailto:a@b.c");
        assert_eq!(
            resolve_href("https://example.com", "docs/"),
            "https://example.com/docs/"
        );
    }

    #[test]
    fn form_encode_decode_roundtrip() {
        assert_eq!(form_encode("rust язык"), "rust+%D1%8F%D0%B7%D1%8B%D0%BA");
        assert_eq!(form_decode("rust+%D1%8F%D0%B7%D1%8B%D0%BA"), "rust язык");
        assert_eq!(form_decode("100%"), "100%");
    }

    #[test]
    fn cp1251_is_decoded() {
        let bytes = [0xCF, 0xF0, 0xE8, 0xE2, 0xE5, 0xF2]; // "Привет"
        assert_eq!(decode_charset(&bytes, Some("windows-1251")), "Привет");
        assert_eq!(decode_charset(&bytes, Some("cp1251")), "Привет");
    }

    #[test]
    fn cp1252_typography_is_decoded() {
        let bytes = [0x93, b'H', b'i', 0x94, b' ', 0x96, b' ', 0x80];
        assert_eq!(decode_charset(&bytes, Some("windows-1252")), "“Hi” – €");
    }

    #[test]
    fn utf8_is_the_default() {
        let bytes = "Привет".as_bytes();
        assert_eq!(decode_charset(bytes, None), "Привет");
        assert_eq!(decode_charset(bytes, Some("utf-8")), "Привет");
    }

    #[test]
    fn meta_charset_is_sniffed() {
        let html = "<html><head><meta charset=\"windows-1251\"><title>Тест</title></head></html>";
        let body = decode_body(html.as_bytes(), "text/html");
        assert_eq!(body, html);
    }

    #[test]
    fn header_charset_parsing() {
        assert_eq!(
            header_charset("text/html; charset=UTF-8"),
            Some("UTF-8".to_string())
        );
        assert_eq!(
            header_charset("text/html; charset=\"koi8-r\""),
            Some("koi8-r".to_string())
        );
        assert_eq!(header_charset("text/html"), None);
    }

    #[test]
    fn error_page_escapes_input() {
        let page = error_page("https://x.test/?a=\"b\"", "<boom>");
        assert!(page.contains("&quot;b&quot;"));
        assert!(page.contains("&lt;boom&gt;"));
        assert!(page.contains("mandarin://newtab"));
    }

    #[test]
    fn page_background_from_html_and_body() {
        assert_eq!(
            page_background("<style>html, body { background-color: #f0f0f2; }</style>"),
            Some(0xF0F0F2)
        );
        assert_eq!(
            page_background("<style>body{margin:0;background:#fff}</style><body>"),
            Some(0xFFFFFF)
        );
        assert_eq!(
            page_background("<html style=\"background: rgb(20, 20, 24)\"><body>"),
            Some(0x141418)
        );
        // html wins over body.
        assert_eq!(
            page_background("<style>html{background:#000} body{background:#fff}</style>"),
            Some(0x000000)
        );
    }

    #[test]
    fn page_background_ignores_unsupported_values() {
        assert_eq!(
            page_background("<style>html{background:light-dark(#eee,#222)}</style>"),
            None
        );
        assert_eq!(
            page_background("<style>body{background: url(a.png) no-repeat}</style>"),
            None
        );
        assert_eq!(page_background("<p>plain</p>"), None);
    }

    #[test]
    fn color_tokens() {
        assert_eq!(parse_color("#abc"), Some(0xAABBCC));
        assert_eq!(parse_color("#123456"), Some(0x123456));
        assert_eq!(parse_color("rgba(255,136,0,0.5)"), None);
        assert_eq!(parse_color("rgba(255,136,0,1)"), Some(0xFF8800));
        assert_eq!(parse_color("rgb(0,0,0)"), Some(0x000000));
        assert_eq!(parse_color("white"), Some(0xFFFFFF));
        assert_eq!(parse_color("linear-gradient"), None);
    }

    #[test]
    fn pretty_and_wire_urls() {
        let url = "https://ru.wikipedia.org/wiki/%D0%97%D0%B0%D0%B3%D0%BB%D0%B0%D0%B2%D0%BD%D0%B0%D1%8F_%D1%81%D1%82%D1%80%D0%B0%D0%BD%D0%B8%D1%86%D0%B0";
        assert_eq!(
            pretty_url(url),
            "https://ru.wikipedia.org/wiki/Заглавная_страница"
        );
        // Escapes that are not UTF-8 text stay as they are.
        assert_eq!(
            pretty_url("https://a.test/?q=100%25%20x"),
            "https://a.test/?q=100%25%20x"
        );
        assert_eq!(pretty_url("mandarin://newtab"), "mandarin://newtab");

        assert_eq!(
            encode_request_url("https://a.test/wiki/Заглавная страница"),
            "https://a.test/wiki/%D0%97%D0%B0%D0%B3%D0%BB%D0%B0%D0%B2%D0%BD%D0%B0%D1%8F%20%D1%81%D1%82%D1%80%D0%B0%D0%BD%D0%B8%D1%86%D0%B0"
        );
        // Round trip: a pretty URL encodes back to the wire form.
        assert_eq!(encode_request_url(&pretty_url(url)), url);
        assert_eq!(encode_request_url("mandarin://newtab"), "mandarin://newtab");
    }
    #[test]
    fn relative_parent_directory() {
        assert_eq!(
            resolve_href("https://example.com/docs/pages/index.html", "../test.html"),
            "https://example.com/docs/test.html"
        );
    }

    #[test]
    fn relative_multiple_parent_directories() {
        assert_eq!(
            resolve_href("https://example.com/a/b/c/index.html", "../../page.html"),
            "https://example.com/a/page.html"
        );
    }

    #[test]
    fn relative_current_directory() {
        assert_eq!(
            resolve_href("https://example.com/docs/index.html", "./page.html"),
            "https://example.com/docs/page.html"
        );
    }

    #[test]
    fn relative_directory_preserves_slash() {
        assert_eq!(
            resolve_href("https://example.com/docs/index.html", "assets/"),
            "https://example.com/docs/assets/"
        );
    }

    #[test]
    fn path_normalization_preserves_query() {
        assert_eq!(
            normalize_path("/docs/../search?q=rust&page=2"),
            "/search?q=rust&page=2"
        );
    }

    #[test]
    fn path_normalization_preserves_fragment() {
        assert_eq!(normalize_path("/docs/../page#section"), "/page#section");
    }

    #[test]
    fn path_normalization_preserves_empty_segments() {
        assert_eq!(normalize_path("/a//b"), "/a//b");
    }

    #[test]
    fn path_normalization_does_not_escape_root() {
        assert_eq!(normalize_path("/../../index.html"), "/index.html");
    }

    #[test]
    fn path_normalization_preserves_terminal_directory() {
        assert_eq!(normalize_path("/docs/sub/.."), "/docs/");

        assert_eq!(normalize_path("/docs/."), "/docs/");
    }

    #[test]
    fn base_with_query_and_without_path() {
        assert_eq!(
            resolve_href("https://example.com?q=123", "page.html"),
            "https://example.com/page.html"
        );
    }

    #[test]
    fn image_mime_is_not_html() {
        let result = html_from_body(b"<script>test()</script>", "image/png");

        assert!(!result.contains("<script>"));
        assert!(result.contains("image/png"));
    }

    #[test]
    fn plain_text_is_escaped() {
        let result = html_from_body(b"<strong>Mandarin</strong>", "text/plain");

        assert!(result.contains("&lt;strong&gt;"));
        assert!(!result.contains("<strong>"));
    }

    #[test]
    fn json_is_displayed_as_text() {
        let result = html_from_body(br#"{"name":"Mandarin"}"#, "application/json");

        assert!(result.contains("<pre>"));
        assert!(result.contains("Mandarin"));
    }
}
