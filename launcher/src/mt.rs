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
    let (masked, tokens) = mask(text);
    let translated =
        edge_translate(language, &masked).or_else(|| google_rpc_translate(language, &masked))?;
    if translated.trim().is_empty() {
        return None;
    }
    Some(unmask(&translated, &tokens))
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
fn mask(text: &str) -> (String, HashMap<String, String>) {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut tokens = HashMap::new();
    let mut i = 0;
    let mut next = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let lower = rest.to_ascii_lowercase();
        let link = if lower.starts_with("https://") || lower.starts_with("http://") {
            let len = rest
                .char_indices()
                .find(|&(_, c)| c.is_whitespace() || matches!(c, ')' | ']' | '>' | '"' | '\''))
                .map_or(rest.len(), |(at, _)| at);
            Some(len)
        } else {
            None
        };
        if let Some(len) = link {
            let original: String = rest.chars().take(len).collect();
            let count = original.chars().count();
            let token = format!("ZXQMT{next}QZX");
            next += 1;
            tokens.insert(token.clone(), original);
            out.push_str(&token);
            i += count;
            continue;
        }
        if chars[i] == '`' {
            if let Some(close) = chars[i + 1..].iter().position(|&c| c == '`') {
                let end = i + 1 + close;
                let original: String = chars[i..=end].iter().collect();
                // A single-character code span like `a` is still code; keep it masked.
                let token = format!("ZXQMT{next}QZX");
                next += 1;
                tokens.insert(token.clone(), original);
                out.push_str(&token);
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    (out, tokens)
}

fn unmask(text: &str, tokens: &HashMap<String, String>) -> String {
    let mut out = text.to_owned();
    for (token, original) in tokens {
        out = out.replace(token, original);
    }
    out
}

/// Splits `text` into translatable pieces at most `max` chars long, keeping every original char
/// in order so the translated pieces join back into the whole text.
fn split_long(text: &str, max: usize) -> Vec<String> {
    if text.chars().count() <= max {
        return vec![text.to_owned()];
    }
    let mut pieces = Vec::new();
    let mut current = String::new();
    for line in text.split_inclusive('\n') {
        if current.chars().count() + line.chars().count() > max && !current.is_empty() {
            pieces.push(std::mem::take(&mut current));
        }
        if line.chars().count() > max {
            for chunk in line.chars().collect::<Vec<_>>().chunks(max) {
                pieces.push(chunk.iter().collect());
            }
        } else {
            current.push_str(line);
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

fn is_fence(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

/// A description as translatable and untouched pieces, in order. Fenced code blocks and blank
/// lines are passed through; paragraphs are translated whole.
fn markdown_parts(body: &str) -> Vec<(bool, String)> {
    const MAX: usize = 1600;
    let mut parts = Vec::new();
    let mut buffer = String::new();
    let mut fence = false;
    let flush = |buffer: &mut String, parts: &mut Vec<(bool, String)>| {
        if buffer.is_empty() {
            return;
        }
        let text = std::mem::take(buffer);
        for piece in split_long(&text, MAX) {
            if !piece.trim().is_empty() {
                parts.push((true, piece));
            }
        }
    };
    for line in body.split_inclusive('\n') {
        if is_fence(line) {
            flush(&mut buffer, &mut parts);
            fence = !fence;
            parts.push((false, line.to_owned()));
            continue;
        }
        if fence {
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
            let mut done_entries = results.into_inner().unwrap_or_else(|e| e.into_inner());
            {
                let mut cache = cache().lock().unwrap_or_else(|e| e.into_inner());
                if cache.language == Some(language) {
                    for (text, translated) in &done_entries {
                        cache.entries.insert(text.clone(), translated.clone());
                    }
                    save(&cache, language);
                    for (text, _) in &done_entries {
                        cache.pending.remove(text);
                    }
                }
                // Entries that failed to translate are no longer pending, so a later view retries.
                cache.pending.clear();
                done_entries.clear();
            }
            done();
        });
    if spawned.is_err() {
        // No thread: leave the originals on screen.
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
        let restored = unmask(&masked, &tokens);
        assert_eq!(restored, "Use `toggle` from https://example.com/a?b=1 now");
    }
}
