use crate::download_resolver::{
    PlainHttp, ResolveError, ResolvedDownload, ResolvedFile, body_text, network_error,
    reject_downgrade, retry_after,
};
use reqwest::{
    Client, StatusCode, Url,
    header::{CONTENT_TYPE, COOKIE, HeaderMap, HeaderValue, LOCATION, REFERER},
};
use std::{collections::BTreeMap, time::Duration};

const ORIGIN: &str = "https://filekeeper.net";
const MAX_REDIRECTS: usize = 5;
const MAX_COUNTDOWN_SECONDS: u64 = 30;

pub(crate) fn is_filekeeper_url(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some("filekeeper.net")
}

/// Reads a `data-<name>="..."` attribute from the download form.
pub(crate) fn read_attribute(html: &str, name: &str) -> Option<String> {
    let needle = format!("data-{name}=\"");
    let start = html.find(&needle)? + needle.len();
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_owned())
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn build_form_body(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_cookie_pair(set_cookie: &str) -> Option<(String, String)> {
    let pair = set_cookie.split(';').next()?.trim();
    let separator = pair.find('=')?;
    if separator == 0 {
        return None;
    }
    Some((
        pair[..separator].to_owned(),
        pair[separator + 1..].to_owned(),
    ))
}

fn cookie_header(cookies: &BTreeMap<String, String>) -> Option<HeaderValue> {
    if cookies.is_empty() {
        return None;
    }
    let joined = cookies
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    HeaderValue::from_str(&joined).ok()
}

struct Page {
    status: StatusCode,
    body: Option<String>,
    url: String,
    left_site: bool,
}

async fn request(
    client: &Client,
    mut url_str: String,
    cookies: &mut BTreeMap<String, String>,
    mut form: Option<(String, String)>,
) -> Result<Page, ResolveError> {
    for _ in 0..=MAX_REDIRECTS {
        let mut url = Url::parse(&url_str).map_err(|_| "Invalid FileKeeper URL")?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Invalid FileKeeper redirect URL".into());
        }
        PlainHttp::Refused.require_secure(&url)?;
        if !crate::public_address::is_public_host(&url) {
            return Err("Download host is not a public internet address".into());
        }
        let mut headers = HeaderMap::new();
        if let Some(cookie) = cookie_header(cookies) {
            headers.insert(COOKIE, cookie);
        }
        let response = match form.as_ref() {
            Some((referer, body)) => {
                headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_static("application/x-www-form-urlencoded"),
                );
                if let Ok(value) = HeaderValue::from_str(referer) {
                    headers.insert(REFERER, value);
                }
                client
                    .post(url.clone())
                    .headers(headers)
                    .body(body.clone())
                    .send()
                    .await
                    .map_err(network_error)?
            }
            None => client
                .get(url.clone())
                .headers(headers)
                .send()
                .await
                .map_err(network_error)?,
        };
        for value in response.headers().get_all("set-cookie") {
            if let Ok(text) = value.to_str()
                && let Some((name, val)) = parse_cookie_pair(text)
            {
                cookies.insert(name, val);
            }
        }
        let status = response.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Err(ResolveError::RateLimited {
                message: "FileKeeper rate limit reached, try again later".into(),
                retry_after: retry_after(response.headers()),
            });
        }
        let Some(location) = response
            .headers()
            .get(LOCATION)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
        else {
            let body = body_text(response).await.ok();
            return Ok(Page {
                status,
                body,
                url: url.to_string(),
                left_site: false,
            });
        };
        let next = url
            .join(&location)
            .map_err(|_| "Invalid FileKeeper redirect location")?;
        reject_downgrade(&url, &next)?;
        if !crate::public_address::is_public_host(&next) {
            return Err("Download host is not a public internet address".into());
        }
        url = next;
        url_str = url.to_string();
        if url.origin().ascii_serialization() != ORIGIN {
            return Ok(Page {
                status,
                body: None,
                url: url_str,
                left_site: true,
            });
        }
        // XFileSharing stores the file code in a cookie and redirects with a GET.
        form = None;
    }
    Err("FileKeeper redirected too many times".into())
}

pub(crate) async fn resolve(client: &Client, uri: &str) -> Result<ResolvedDownload, ResolveError> {
    let parsed = Url::parse(uri).map_err(|_| "Invalid FileKeeper URL")?;
    if !is_filekeeper_url(&parsed) {
        return Err("Invalid FileKeeper URL".into());
    }
    let mut cookies = BTreeMap::new();
    let page = request(client, uri.to_owned(), &mut cookies, None).await?;
    if page.status == StatusCode::NOT_FOUND {
        return Err("The FileKeeper file was not found".into());
    }
    if !page.status.is_success() || page.left_site {
        return Err(ResolveError::Http(page.status));
    }
    let html = page.body.unwrap_or_default();
    let code = read_attribute(&html, "code")
        .filter(|c| !c.is_empty())
        .ok_or("Could not find the FileKeeper download form")?;
    if read_attribute(&html, "has-password").as_deref() == Some("true") {
        return Err("FileKeeper file is password protected".into());
    }
    if read_attribute(&html, "has-captcha").as_deref() == Some("true") {
        return Err("FileKeeper requires a captcha for this file".into());
    }
    let countdown = read_attribute(&html, "countdown")
        .and_then(|c| c.trim().parse::<f64>().ok())
        .filter(|c| c.is_finite() && *c > 0.0)
        .map_or(0, |c| (c as u64).min(MAX_COUNTDOWN_SECONDS));
    if countdown > 0 {
        tokio::time::sleep(Duration::from_secs(countdown)).await;
    }
    let rand = read_attribute(&html, "rand").unwrap_or_default();
    let referer = read_attribute(&html, "referer").unwrap_or_default();
    let method = read_attribute(&html, "method").filter(|m| !m.is_empty());
    let body = build_form_body(&[
        ("op", "download2"),
        ("id", &code),
        ("rand", &rand),
        ("referer", &referer),
        ("method_free", method.as_deref().unwrap_or("Free download")),
        ("down_direct", "1"),
    ]);
    let result = request(
        client,
        page.url.clone(),
        &mut cookies,
        Some((page.url, body)),
    )
    .await?;
    if !result.left_site {
        return Err("FileKeeper did not return a download link".into());
    }
    Ok(ResolvedDownload {
        files: vec![ResolvedFile {
            url: result.url,
            name: None,
            headers: HeaderMap::new(),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_https_filekeeper_origin() {
        assert!(is_filekeeper_url(
            &Url::parse("https://filekeeper.net/abc123").unwrap()
        ));
        for uri in [
            "http://filekeeper.net/abc123",
            "https://www.filekeeper.net/abc123",
            "https://filekeeper.net.attacker.test/abc123",
        ] {
            assert!(!is_filekeeper_url(&Url::parse(uri).unwrap()), "{uri}");
        }
    }

    #[test]
    fn reads_data_attributes_and_builds_encoded_form() {
        let html = r#"<form data-code="abc123" data-rand="r+1" data-countdown="5" data-has-captcha="false"></form>"#;
        assert_eq!(read_attribute(html, "code").as_deref(), Some("abc123"));
        assert_eq!(read_attribute(html, "rand").as_deref(), Some("r+1"));
        assert_eq!(read_attribute(html, "countdown").as_deref(), Some("5"));
        assert_eq!(
            read_attribute(html, "has-captcha").as_deref(),
            Some("false")
        );
        assert_eq!(read_attribute(html, "missing"), None);
        assert_eq!(
            build_form_body(&[("op", "download2"), ("method_free", "Free download")]),
            "op=download2&method_free=Free%20download"
        );
    }

    #[test]
    fn parses_cookie_pairs_and_ignores_invalid_entries() {
        assert_eq!(
            parse_cookie_pair("file_code=abc; Path=/; HttpOnly"),
            Some(("file_code".to_owned(), "abc".to_owned()))
        );
        assert_eq!(parse_cookie_pair("=invalid"), None);
        assert_eq!(parse_cookie_pair("no_equals"), None);
    }
}
