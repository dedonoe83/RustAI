use super::require;
use crate::aum::Risk;
use crate::config::Config;
use crate::paths;
use scraper::{Html, Selector};

const MAX_DOWNLOAD_BYTES: usize = 50_000_000;
const USER_AGENT: &str = "KaliAgentWorkflow/0.1 (personal assistant)";

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .expect("http client")
}

fn http_url(url: &str) -> Result<String, String> {
    let u = reqwest::Url::parse(url)
        .map_err(|_| "Use a complete http:// or https:// URL.".to_string())?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return Err("Use a complete http:// or https:// URL.".into());
    }
    if !u.host_str().is_some() {
        return Err("Use a complete http:// or https:// URL.".into());
    }
    if u.username() != "" || u.password().is_some() {
        return Err("URLs containing embedded credentials are not allowed.".into());
    }
    Ok(url.to_string())
}

pub fn web_search(query: &str) -> String {
    let body = match client()
        .post("https://html.duckduckgo.com/html/")
        .form(&[("q", query)])
        .send()
    {
        Ok(r) => match r.text() {
            Ok(t) => t,
            Err(e) => return format!("Search failed: {e}"),
        },
        Err(e) => return format!("Search failed: {e}"),
    };
    let doc = Html::parse_document(&body);
    let sel = Selector::parse("a.result__a").unwrap();
    let mut out = Vec::new();
    for el in doc.select(&sel).take(8) {
        let title = el.text().collect::<String>();
        let href = el.value().attr("href").unwrap_or("");
        out.push(format!("- {title}\n  {href}"));
    }
    if out.is_empty() {
        "No results found.".into()
    } else {
        out.join("\n")
    }
}

pub fn browse_page(url: &str) -> String {
    let url = match http_url(url) {
        Ok(u) => u,
        Err(e) => return format!("I can only open complete http:// or https:// URLs. ({e})"),
    };
    let body = match client().get(&url).send().and_then(|r| r.text()) {
        Ok(t) => t,
        Err(e) => return format!("Could not read page: {e}"),
    };
    let doc = Html::parse_document(&body);
    let sel = Selector::parse("title, p, h1, h2, li").unwrap();
    let mut out = Vec::new();
    for el in doc.select(&sel).take(200) {
        let text: String = el.text().collect::<Vec<_>>().join(" ");
        let text = text.trim();
        if !text.is_empty() {
            out.push(text.to_string());
            if out.iter().map(|s| s.len()).sum::<usize>() > 20_000 {
                break;
            }
        }
    }
    if out.is_empty() {
        "Page contained no readable text.".into()
    } else {
        out.join("\n")
    }
}

pub fn download_file(cfg: &Config, url: &str, path: &str) -> String {
    let url = match http_url(url) {
        Ok(u) => u,
        Err(e) => return e,
    };
    let dest = match paths::resolve_allowed(path, &cfg.workspace, &cfg.allowed_roots) {
        Ok(p) => p,
        Err(e) => return format!("Could not download file: {e}"),
    };
    let resp = match client().get(&url).send() {
        Ok(r) => r,
        Err(e) => return format!("Could not download file: {e}"),
    };
    if resp.content_length().map(|l| l as usize).unwrap_or(0) > MAX_DOWNLOAD_BYTES {
        return format!("File exceeds the {MAX_DOWNLOAD_BYTES}-byte download limit.");
    }
    let bytes = match resp.bytes() {
        Ok(b) if b.len() <= MAX_DOWNLOAD_BYTES => b,
        Ok(_) => return format!("File exceeds the {MAX_DOWNLOAD_BYTES}-byte download limit."),
        Err(e) => return format!("Could not download file: {e}"),
    };
    match std::fs::write(&dest, &bytes) {
        Ok(_) => format!("Downloaded {} bytes to {}", bytes.len(), dest.display()),
        Err(e) => format!("Could not download file: {e}"),
    }
}

pub fn upload_file(cfg: &Config, url: &str, path: &str, confirm: bool) -> String {
    if let Err(e) = require(
        Risk::Destructive,
        confirm,
        &format!("upload {path} to {url}"),
    ) {
        return e;
    }
    let url = match http_url(url) {
        Ok(u) => u,
        Err(e) => return e,
    };
    let src = match paths::resolve_allowed(path, &cfg.workspace, &cfg.allowed_roots) {
        Ok(p) => p,
        Err(e) => return format!("Could not upload file: {e}"),
    };
    let data = match std::fs::read(&src) {
        Ok(d) => d,
        Err(e) => return format!("Could not upload file: {e}"),
    };
    let part = reqwest::blocking::multipart::Part::bytes(data).file_name(
        src.file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default(),
    );
    let form = reqwest::blocking::multipart::Form::new().part("file", part);
    match client().post(&url).multipart(form).send() {
        Ok(r) => format!("Uploaded {} (HTTP {})", src.display(), r.status()),
        Err(e) => format!("Could not upload file: {e}"),
    }
}
