//! Machine translation for text that comes from outside the launcher's own catalogs: the
//! summaries and descriptions of mods, modpacks, resource packs, shader packs and data packs
//! shown in the browser.
//!
//! The launcher's own strings are translated by [`crate::i18n`]; a browser project's text is
//! written by its author in English (or another language), so it is fetched translated when
//! the player reads it in another language. Translations are cached in memory and on disk, and
//! filled in the background: drawing a frame only reads the cache and falls back to the original
//! text until the translation arrives.
//!
//! Markdown descriptions are split into paragraphs, fenced code blocks are left alone, and
//! inline code and links are masked while translating so their text survives unchanged.

use crate::i18n::{self, Language};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Cache {
    language: Option<Language>,
    entries: HashMap<String, String>,
    pending: HashSet<String>,
}

impl Cache {
    fn new() -> Self {
        Self {
            language: None,
            entries: HashMap::new(),
            pending: HashSet::new(),
        }
    }
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache::new()))
}

fn disabled() -> bool {
    std::env::var_os("HORIZON_LAUNCHER_NO_MT").is_some_and(|v| !v.is_empty())
}

/// The browser text to translate takes this language code for the translation service.
fn target(language: Language) -> &'static str {
    match language {
        Language::Chinese => "zh-CN",
        Language::PortugueseBrazil | Language::Portuguese => "pt",
        Language::Filipino => "tl",
        Language::Hebrew => "iw",
        Language::Norwegian => "no",
        other => other.code(),
    }
}

fn cache_file(language: Language) -> PathBuf {
    crate::backend::data_dir()
        .join("translation-cache")
        .join(format!("{}.json", language.code()))
}

fn ensure_loaded(cache: &mut Cache, language: Language) {
    if cache.language == Some(language) {
        return;
    }
    cache.language = Some(language);
    cache.entries.clear();
    cache.pending.clear();
    if let Ok(source) = std::fs::read_to_string(cache_file(language)) {
        if let Ok(saved) = serde_json::from_str::<HashMap<String, String>>(&source) {
            cache.entries = saved;
        }
    }
}

fn save(cache: &Cache, language: Language) {
    let path = cache_file(language);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(body) = serde_json::to_string(&cache.entries) {
        // Write beside the file and rename, so a crash never leaves half a cache behind.
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

/// `text` in the launcher's language when a translation has already arrived, else `text` itself.
pub fn text(text: &str) -> String {
    let language = i18n::current();
    if language == Language::English || disabled() || text.trim().is_empty() {
        return text.to_owned();
    }
    let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
    ensure_loaded(&mut cache, language);
    cache
        .entries
        .get(text)
        .cloned()
        .unwrap_or_else(|| text.to_owned())
}

/// The browser user agent the translation services require; a library request without one is
/// refused by Microsoft's endpoint (`400 Client Browser Version not supported`).
const BROWSER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36 Edg/141.0.0.0";

/// Microsoft's free translate endpoint takes a list of texts and answers each with its
/// translation. It covers the languages the launcher lists except a few small ones.
fn edge_code(language: Language) -> Option<&'static str> {
    match language {
        Language::English => None,
        Language::Chinese => Some("zh-Hans"),
        Language::PortugueseBrazil => Some("pt"),
        Language::Portuguese => Some("pt-PT"),
        Language::Norwegian => Some("nb"),
        // Languages the endpoint refuses (answered 400); those use the Google endpoint below.
        Language::Breton
        | Language::Esperanto
        | Language::Friulian
        | Language::Frisian
        | Language::ScottishGaelic
        | Language::Limburgish
        | Language::Lombard
        | Language::Sakha
        | Language::NorthernSami
        | Language::Silesian
        | Language::Venetian
        | Language::Yiddish => None,
        other => Some(other.code()),
    }
}

fn edge_translate(language: Language, text: &str) -> Option<String> {
    let code = edge_code(language)?;
    let url = format!("{}?from=en&to={code}", horizon_addresses::TRANSLATE_EDGE);
    let body = serde_json::to_string(&[text]).ok()?;
    let response = crate::backend::agent(&url)
        .post(&url)
        .set("content-type", "application/json")
        .set("accept", "*/*")
        .set("User-Agent", BROWSER_AGENT)
        .send_string(&body)
        .ok()?;
    let value: serde_json::Value = response.into_json().ok()?;
    let translated = value
        .get(0)?
        .get("translations")?
        .get(0)?
        .get("text")?
        .as_str()?
        .to_owned();
    (!translated.trim().is_empty()).then_some(translated)
}

/// Google Translate's web front end takes a batched RPC request and covers every language the
/// launcher lists, including the small ones Microsoft's endpoint leaves out.
fn google_rpc_translate(language: Language, text: &str) -> Option<String> {
    let tl = target(language);
    let inner = serde_json::to_string(&serde_json::json!([
        [text, "en", tl, true],
        [serde_json::Value::Null]
    ]))
    .ok()?;
    let f_req = serde_json::to_string(&serde_json::json!([[[
        "MkEWBc",
        inner,
        serde_json::Value::Null,
        "generic"
    ]]]))
    .ok()?;
    let body = format!("f.req={}", encode(&f_req));
    let url = format!(
        "{}?rpcids=MkEWBc&hl=en&soc-app=1&soc-platform=1&soc-device=1&rt=c",
        horizon_addresses::TRANSLATE_GOOGLE_RPC
    );
    let response = crate::backend::agent(&url)
        .post(&url)
        .set(
            "content-type",
            "application/x-www-form-urlencoded;charset=UTF-8",
        )
        .set("User-Agent", BROWSER_AGENT)
        .set("origin", horizon_addresses::TRANSLATE_GOOGLE)
        .set(
            "referer",
            &format!("{}/", horizon_addresses::TRANSLATE_GOOGLE),
        )
        .set("x-same-domain", "1")
        .send_string(&body)
        .ok()?;
    let reply = response.into_string().ok()?;
    for line in reply.lines() {
        if !line.starts_with("[[\"wrb.fr\"") {
            continue;
        }
        let arr: serde_json::Value = serde_json::from_str(line).ok()?;
        let inner: serde_json::Value = serde_json::from_str(arr.get(0)?.get(2)?.as_str()?).ok()?;
        let sentences = inner.get(1)?.get(0)?.get(0)?.get(5)?.as_array()?;
        let mut translated = String::new();
        for sentence in sentences {
            if let Some(piece) = sentence.get(0).and_then(|p| p.as_str()) {
                translated.push_str(piece);
            }
        }
        if !translated.trim().is_empty() {
            return Some(translated);
        }
    }
    None
}

/// Translates a block of text, after masking inline code and bare links, with Microsoft's free
/// endpoint where it supports the language and Google's web RPC otherwise. Returns `None` when
/// the services can't be reached or answer oddly.
fn translate(language: Language, text: &str) -> Option<String> {
    translate_with(text, |core| {
        edge_translate(language, core).or_else(|| google_rpc_translate(language, core))
    })
}

/// The longest piece of text sent to a translation service at once, in characters.
const MAX_CHARS: usize = 1600;

/// Translates `text` through `service`. The whitespace around it, and around each piece of a
/// long text, stays as written: the services drop a trailing newline, and Markdown paragraphs
/// and code fences depend on it.
fn translate_with(text: &str, mut service: impl FnMut(&str) -> Option<String>) -> Option<String> {
    let trimmed = text.trim_start();
    let lead = &text[..text.len() - trimmed.len()];
    let (core, trail) = trimmed.split_at(trimmed.trim_end().len());
    if core.is_empty() {
        return None;
    }
    let (masked, tokens) = mask(core);
    // Long text goes in pieces of at most `MAX_CHARS`, split after masking so a placeholder (the
    // code span or link it stands for) is never cut in two.
    let mut body = String::new();
    for piece in tokens.split(&masked, MAX_CHARS) {
        let trimmed = piece.trim();
        if trimmed.is_empty() {
            body.push_str(&piece);
            continue;
        }
        let start = piece.len() - piece.trim_start().len();
        let translated = service(trimmed)?;
        if translated.trim().is_empty() {
            return None;
        }
        body.push_str(&piece[..start]);
        body.push_str(translated.trim());
        body.push_str(&piece[start + trimmed.len()..]);
    }
    let body = tokens.restore(&body);
    let mut out = String::with_capacity(lead.len() + body.len() + trail.len());
    out.push_str(lead);
    out.push_str(&body);
    out.push_str(trail);
    Some(out)
}

fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Replaces inline code spans and bare URLs with tokens the translator leaves alone.
///
/// A token is `ZXQMT{index}QZX`, with a prefix chosen so that no literal occurrence in `text`
/// can be taken for one: a code span followed by the literal text `ZXQMT0QZX` still comes back
/// as written.
fn mask(text: &str) -> (String, Tokens) {
    let prefix = token_prefix(text);
    let token = |next: usize| format!("{prefix}{next}QZX");
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut originals: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let lower = rest.to_ascii_lowercase();
        if lower.starts_with("https://") || lower.starts_with("http://") {
            // `char_indices` counts bytes: take the slice up to the delimiter, then count its
            // characters to move past it.
            let end = rest
                .char_indices()
                .find(|&(_, c)| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\''))
                .map_or(rest.len(), |(at, _)| at);
            let original = rest[..end].to_owned();
            let count = original.chars().count();
            let token = token(originals.len());
            originals.push(original);
            out.push_str(&token);
            i += count;
            continue;
        }
        if chars[i] == '`' {
            // A code span is delimited by runs of backticks of the same length: find the closing
            // run of exactly this length (` ``a ` b`` ` may hold a single backtick inside).
            let open = chars[i..].iter().take_while(|&&c| c == '`').count();
            let mut at = i + open;
            let mut close = None;
            while at < chars.len() {
                if chars[at] == '`' {
                    let run = chars[at..].iter().take_while(|&&c| c == '`').count();
                    if run == open {
                        close = Some(at + run - 1);
                        break;
                    }
                    at += run;
                } else {
                    at += 1;
                }
            }
            if let Some(end) = close {
                let original: String = chars[i..=end].iter().collect();
                let token = token(originals.len());
                originals.push(original);
                out.push_str(&token);
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    (out, Tokens { prefix, originals })
}

/// The masked tokens of one text: what [`mask`] replaced, and the prefix its placeholders use.
struct Tokens {
    prefix: String,
    originals: Vec<String>,
}

impl Tokens {
    fn placeholder(&self, index: usize) -> String {
        format!("{}{index}QZX", self.prefix)
    }

    /// Puts the original code spans and links back in a translation, in one pass: restored text
    /// is never scanned again, so a restored original can't be taken for another placeholder.
    fn restore(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while !rest.is_empty() {
            let next = (0..self.originals.len())
                .filter_map(|i| {
                    let placeholder = self.placeholder(i);
                    rest.find(&placeholder).map(|at| (at, i, placeholder))
                })
                .min_by_key(|(at, _, _)| *at);
            let Some((at, index, placeholder)) = next else {
                out.push_str(rest);
                break;
            };
            out.push_str(&rest[..at]);
            out.push_str(&self.originals[index]);
            rest = &rest[at + placeholder.len()..];
        }
        out
    }

    /// Splits masked text into pieces at most `max` chars long, at line breaks, between words,
    /// or after a placeholder, and never inside a placeholder, so no code span or link is cut in
    /// two. An original counts as the characters it has, not its placeholder's length.
    fn split(&self, masked: &str, max: usize) -> Vec<String> {
        if masked.chars().count() <= max {
            return vec![masked.to_owned()];
        }
        // The placeholders in order, as (byte offset, byte length, original's chars).
        let mut found: Vec<(usize, usize, usize)> = Vec::new();
        let mut rest = masked;
        let mut base = 0;
        while !rest.is_empty() {
            let next = (0..self.originals.len())
                .filter_map(|i| {
                    let placeholder = self.placeholder(i);
                    rest.find(&placeholder).map(|at| (at, i, placeholder.len()))
                })
                .min_by_key(|(at, _, _)| *at);
            let Some((at, index, len)) = next else {
                break;
            };
            found.push((base + at, len, self.originals[index].chars().count().max(1)));
            base += at + len;
            rest = &rest[at + len..];
        }
        // Units kept whole: a placeholder, a run of whitespace, or a word up to any whitespace
        // (a URL or inline code in the making, or plain letters); a word longer than `max` is
        // cut every `max` chars.
        struct Unit {
            chars: usize,
            text: String,
            keep: bool,
        }
        let mut units: Vec<Unit> = Vec::new();
        let mut i = 0;
        let mut next = 0;
        while i < masked.len() {
            if let Some(&(_, len, chars)) = found.get(next).filter(|&&(at, _, _)| at == i) {
                units.push(Unit {
                    chars,
                    text: masked[i..i + len].to_owned(),
                    keep: true,
                });
                i += len;
                next += 1;
                continue;
            }
            let c = masked[i..].chars().next().unwrap_or('\u{0}');
            let end = if c.is_whitespace() {
                i + masked[i..]
                    .char_indices()
                    .find(|&(_, ch)| !ch.is_whitespace())
                    .map_or(masked.len() - i, |(at, _)| at)
            } else {
                i + masked[i..]
                    .char_indices()
                    .find(|&(_, ch)| ch.is_whitespace())
                    .map_or(masked.len() - i, |(at, _)| at)
            };
            let text = masked[i..end].to_owned();
            let chars = text.chars().count();
            let keep = chars <= max;
            units.push(Unit {
                chars: chars.min(max),
                text,
                keep,
            });
            i = end;
        }
        // A cut happens before a unit (or, for a unit longer than `max`, inside it) when the
        // current piece can't take it.
        let mut pieces: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut chars = 0;
        let mut push_current = |current: &mut String, chars: &mut usize| {
            if !current.is_empty() {
                pieces.push(std::mem::take(current));
                *chars = 0;
            }
        };
        for unit in units {
            if chars + unit.chars > max {
                push_current(&mut current, &mut chars);
            }
            if unit.keep {
                current.push_str(&unit.text);
                chars += unit.chars;
            } else {
                // Longest word: cut it every `max` chars.
                for ch in unit.text.chars() {
                    if chars == max {
                        push_current(&mut current, &mut chars);
                    }
                    current.push(ch);
                    chars += 1;
                }
            }
        }
        push_current(&mut current, &mut chars);
        pieces
    }
}

/// A placeholder prefix that `text` doesn't contain as `{prefix}<number>QZX`, so a token of the
/// mask can't collide with the author's own text.
fn token_prefix(text: &str) -> String {
    let mut prefix = String::from("ZXQMT");
    loop {
        let mut rest = text;
        let mut collision = false;
        while let Some(at) = rest.find(&prefix) {
            let after = &rest[at + prefix.len()..];
            let digits = after.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 && after[digits..].starts_with("QZX") {
                collision = true;
                break;
            }
            rest = after;
        }
        if !collision {
            return prefix;
        }
        prefix.push('X');
    }
}

/// The opening line of a fenced code block: the marker character and how many of it.
fn fence_open(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let marker = trimmed.chars().next().filter(|&c| c == '`' || c == '~')?;
    let len = trimmed.chars().take_while(|&c| c == marker).count();
    (len >= 3).then_some((marker, len))
}

/// Whether `line` closes a block opened by `(marker, len)`: the same marker, at least as many
/// times, and nothing else on the line.
fn fence_close(line: &str, open: (char, usize)) -> bool {
    let trimmed = line.trim();
    let marker = match trimmed.chars().next() {
        Some(c) if c == open.0 => c,
        _ => return false,
    };
    let len = trimmed.chars().take_while(|&c| c == marker).count();
    len >= open.1 && trimmed[len..].trim().is_empty()
}

/// A description as translatable and untouched pieces, in order. Fenced code blocks and blank
/// lines are passed through; paragraphs are translated whole.
fn markdown_parts(body: &str) -> Vec<(bool, String)> {
    let mut parts = Vec::new();
    let mut buffer = String::new();
    let mut fence: Option<(char, usize)> = None;
    let flush = |buffer: &mut String, parts: &mut Vec<(bool, String)>| {
        if buffer.is_empty() {
            return;
        }
        let text = std::mem::take(buffer);
        if !text.trim().is_empty() {
            parts.push((true, text));
        }
    };
    for line in body.split_inclusive('\n') {
        if let Some(open) = fence {
            parts.push((false, line.to_owned()));
            if fence_close(line, open) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = fence_open(line) {
            flush(&mut buffer, &mut parts);
            fence = Some(open);
            parts.push((false, line.to_owned()));
            continue;
        }
        if line.trim().is_empty() {
            flush(&mut buffer, &mut parts);
            parts.push((false, line.to_owned()));
        } else {
            buffer.push_str(line);
        }
    }
    flush(&mut buffer, &mut parts);
    parts
}

/// The translatable pieces of a Markdown description, for [`prefetch`].
pub fn markdown_units(body: &str) -> Vec<String> {
    markdown_parts(body)
        .into_iter()
        .filter_map(|(translatable, text)| translatable.then_some(text))
        .collect()
}

/// A Markdown description in the launcher's language: translated pieces from the cache, originals
/// where no translation has arrived yet. Code fences, inline code and links are left intact.
pub fn markdown(body: &str) -> String {
    if i18n::current() == Language::English || disabled() {
        return body.to_owned();
    }
    markdown_parts(body)
        .into_iter()
        .map(|(translatable, text)| {
            if translatable {
                self::text(&text)
            } else {
                text
            }
        })
        .collect()
}

/// Translates `texts` in the background for the current language. `done` runs once afterwards
/// (also when there was nothing to do, so the caller can drop the wake-up), on a background thread.
pub fn prefetch<I>(texts: I, done: impl FnOnce() + Send + 'static)
where
    I: IntoIterator<Item = String>,
{
    let language = i18n::current();
    if language == Language::English || disabled() {
        return;
    }
    let mut todo = Vec::new();
    {
        let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
        ensure_loaded(&mut cache, language);
        let mut seen = HashSet::new();
        for text in texts {
            if text.trim().is_empty() || !text.chars().any(|c| c.is_alphabetic()) {
                continue;
            }
            if cache.entries.contains_key(&text)
                || cache.pending.contains(&text)
                || !seen.insert(text.clone())
            {
                continue;
            }
            cache.pending.insert(text.clone());
            todo.push(text);
        }
    }
    if todo.is_empty() {
        let _ = std::thread::Builder::new()
            .name("mt-wake".into())
            .spawn(done);
        return;
    }
    // This batch's own texts, so finishing it never clears another batch's reservations
    // (a search and an open project translate at the same time).
    let batch: Vec<String> = todo.clone();
    let inner = batch.clone();
    let spawned = std::thread::Builder::new()
        .name("mt-prefetch".into())
        .spawn(move || {
            let queue = Mutex::new(VecDeque::from(todo));
            let results = Mutex::new(Vec::<(String, String)>::new());
            let workers = queue
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .len()
                .clamp(1, 4);
            std::thread::scope(|scope| {
                for _ in 0..workers {
                    scope.spawn(|| loop {
                        let next = queue.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                        let Some(text) = next else { break };
                        if let Some(translated) = translate(language, &text) {
                            results
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push((text, translated));
                        }
                    });
                }
            });
            let done_entries = results.into_inner().unwrap_or_else(|e| e.into_inner());
            {
                let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
                if cache.language == Some(language) {
                    for (text, translated) in &done_entries {
                        cache.entries.insert(text.clone(), translated.clone());
                    }
                    save(&cache, language);
                    // Every text of this batch leaves `pending`, translated or not: one that
                    // failed can be asked for again by a later view.
                    for text in &inner {
                        cache.pending.remove(text);
                    }
                }
            }
            done();
        });
    if spawned.is_err() {
        // No thread: release this batch's reservations so a later view tries again, and leave
        // the originals on screen.
        let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
        for text in &batch {
            cache.pending.remove(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_keeps_code_fences_and_blank_lines() {
        let body = "Hello world.\n\n```rust\nfn main() {}\n```\n\nSecond paragraph.";
        let parts = markdown_parts(body);
        assert_eq!(
            parts
                .iter()
                .map(|(t, s)| (*t, s.as_str()))
                .collect::<Vec<_>>(),
            vec![
                (true, "Hello world.\n"),
                (false, "\n"),
                (false, "```rust\n"),
                (false, "fn main() {}\n"),
                (false, "```\n"),
                (false, "\n"),
                (true, "Second paragraph.")
            ]
        );
    }

    #[test]
    fn inline_code_and_links_are_masked_and_restored() {
        let (masked, tokens) = mask("Use `toggle` from https://example.com/a?b=1 now");
        assert!(!masked.contains("toggle"));
        assert!(!masked.contains("https://"));
        let restored = tokens.restore(&masked);
        assert_eq!(restored, "Use `toggle` from https://example.com/a?b=1 now");
    }

    #[test]
    fn a_url_with_accents_is_masked_whole() {
        let (masked, tokens) = mask("See https://example.com/ééé end");
        assert_eq!(masked, "See ZXQMT0QZX end");
        assert_eq!(tokens.restore(&masked), "See https://example.com/ééé end");
    }

    #[test]
    fn a_placeholder_in_the_text_comes_back_as_written() {
        let original = "`a` and ZXQMT0QZX both stay";
        let (masked, tokens) = mask(original);
        // The mask's own token can't collide with the literal one: the prefix grew.
        assert!(masked.contains("ZXQMTX0QZX"));
        assert!(masked.contains("ZXQMT0QZX"));
        assert_eq!(tokens.restore(&masked), original);
        // A translation that leaves placeholders alone restores both parts as written.
        let translated = masked.replace(" and ", " et ");
        assert_eq!(tokens.restore(&translated), "`a` et ZXQMT0QZX both stay");
    }

    #[test]
    fn double_backtick_code_spans_keep_inner_backticks() {
        let original = "Write ``hello ` world`` here";
        let (masked, tokens) = mask(original);
        assert_eq!(masked, "Write ZXQMT0QZX here");
        assert_eq!(tokens.restore(&masked), original);
        let original = "A ``a`` and `b`";
        let (masked, tokens) = mask(original);
        assert_eq!(masked, "A ZXQMT0QZX and ZXQMT1QZX");
        assert_eq!(tokens.restore(&masked), original);
    }

    #[test]
    fn long_lines_split_between_words_and_never_inside_code() {
        let head = "a ".repeat(1599);
        let original = format!("{head}`hello world` tail");
        let (masked, tokens) = mask(&original);
        let pieces = tokens.split(&masked, MAX_CHARS);
        assert!(pieces.len() > 1);
        for piece in &pieces {
            assert!(piece.chars().count() <= MAX_CHARS);
            // No piece holds half a placeholder: every placeholder in it is complete.
            let opens = piece.matches("ZXQMT").count();
            let closes = piece.matches("QZX").count();
            assert_eq!(opens, closes);
        }
        let joined: String = pieces.concat();
        assert_eq!(tokens.restore(&joined), original);
    }

    #[test]
    fn a_word_longer_than_the_limit_is_cut() {
        let masked = "a".repeat(MAX_CHARS + 5);
        let tokens = Tokens {
            prefix: "ZXQMT".into(),
            originals: Vec::new(),
        };
        let pieces = tokens.split(&masked, MAX_CHARS);
        assert_eq!(pieces, vec!["a".repeat(MAX_CHARS), "aaaaa".to_owned()]);
    }

    #[test]
    fn a_four_backtick_fence_holds_triple_backticks() {
        let body = "Before.\n\n````md\n```rust\nfn main() {}\n```\n````\n\nAfter.";
        let parts = markdown_parts(body);
        let translatable: Vec<&str> = parts
            .iter()
            .filter(|(t, _)| *t)
            .map(|(_, s)| s.as_str())
            .collect();
        assert_eq!(translatable, vec!["Before.\n", "After."]);
        let untouched: Vec<&str> = parts
            .iter()
            .filter(|(t, _)| !*t)
            .map(|(_, s)| s.as_str())
            .collect();
        assert!(untouched.contains(&"```rust\n"));
        assert!(untouched.contains(&"```\n"));
        assert!(untouched.contains(&"````\n"));
    }

    #[test]
    fn markdown_boundary_whitespace_survives_translation() {
        // The service drops the trailing newline, as Google's does: the paragraph keeps it.
        let out = translate_with("Hello world.\n", |core| {
            assert_eq!(core, "Hello world.");
            Some("Bonjour le monde.".to_owned())
        });
        assert_eq!(out.as_deref(), Some("Bonjour le monde.\n"));
        // A leading newline and trailing one both stay.
        let out = translate_with("  Hello world.\n", |core| Some(format!("[{core}]")));
        assert_eq!(out.as_deref(), Some("  [Hello world.]\n"));
    }

    #[test]
    fn long_text_is_translated_in_pieces_and_rejoined_with_its_newlines() {
        let text = format!("{}\n\n{}", "x ".repeat(1000), "y ".repeat(10));
        let mut seen = Vec::new();
        let out = translate_with(&text, |core| {
            seen.push(core.to_owned());
            Some(core.to_uppercase())
        });
        assert!(seen.len() > 1);
        for piece in &seen {
            assert!(piece.chars().count() <= MAX_CHARS);
        }
        let out = out.unwrap();
        assert!(out.contains("\n\n"));
        assert_eq!(out.matches("Y").count(), 10);
    }
}
