//! Trusted, opt-in companion to m7_gateway.py for the standalone Codex client.
//! Build separately against the matching OpenAI release. Only this process
//! handles login state. There is no user-configurable destination or header.
use codex_http_client::{HttpClientFactory, OutboundProxyPolicy};
use codex_login::{
    AuthCredentialsStoreMode, AuthManager, AuthRouteConfig, CodexAuth, default_client,
};
use codex_model_provider::auth_provider_from_auth;
use reqwest::{Client, Response, StatusCode, header};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

const MODELS: &str = "https://chatgpt.com/backend-api/codex/models?client_version=0.178.0";
const RESPONSES: &str = "https://chatgpt.com/backend-api/codex/responses";
const MODEL: &str = "gpt-6.2-sol";
const MIB: usize = 1 << 20;

fn available(catalog: &Value) -> bool {
    catalog["models"].as_array().is_some_and(|models| {
        models.iter().any(|entry| {
            entry["slug"] == MODEL
                && entry["visibility"] == "list"
                && entry["supported_reasoning_levels"]
                    .as_array()
                    .is_some_and(|levels| levels.iter().any(|level| level["effort"] == "medium"))
        })
    })
}

fn permitted(body: &[u8]) -> bool {
    let Ok(Value::Object(fields)) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    fields.get("model").and_then(Value::as_str) == Some(MODEL)
        && fields.get("stream") == Some(&Value::Bool(true))
        && fields.get("store") == Some(&Value::Bool(false))
        && fields
            .get("reasoning")
            .is_some_and(|r| r["effort"] == "medium")
        && fields.get("input").is_some_and(Value::is_array)
        && fields.keys().all(|k| {
            matches!(
                k.as_str(),
                "model"
                    | "stream"
                    | "store"
                    | "reasoning"
                    | "input"
                    | "text"
                    | "include"
                    | "instructions"
                    | "tools"
                    | "tool_choice"
                    | "parallel_tool_calls"
                    | "prompt_cache_key"
                    | "client_metadata"
            )
        })
}

fn check_status(response: &Response) -> Result<(), u8> {
    match response.status() {
        StatusCode::OK => Ok(()),
        StatusCode::BAD_REQUEST => Err(40),
        StatusCode::UNAUTHORIZED => Err(41),
        StatusCode::FORBIDDEN => Err(43),
        StatusCode::TOO_MANY_REQUESTS => Err(49),
        _ => Err(50),
    }
}

// A header is a diagnostic, not a substitute for validating the event
// stream. Only this fixed classification crosses the process boundary.
fn media_class(value: Option<&header::HeaderValue>) -> u8 {
    let Some(value) = value else { return b'M' };
    let Ok(raw) = value.to_str() else { return b'O' };
    match raw
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "text/event-stream" => b'E',
        "application/json" => b'J',
        "text/plain" => b'P',
        "application/octet-stream" => b'B',
        "text/html" => b'H',
        _ => b'O',
    }
}

// Codex can report a different effective model through HTTP headers.
// Allow the requested slug and its dated releases. Keep raw values here.
fn check_model(headers: &header::HeaderMap) -> Result<(), u8> {
    for name in ["openai-model", "x-openai-model"] {
        for value in headers.get_all(name) {
            let model = value.to_str().map_err(|_| 52u8)?;
            if model == MODEL {
                continue;
            }
            let suffix = model.strip_prefix(MODEL).ok_or(52u8)?.as_bytes();
            if suffix.len() != 11
                || !suffix.iter().enumerate().all(|(i, c)| match i {
                    0 | 5 | 8 => *c == b'-',
                    _ => c.is_ascii_digit(),
                })
            {
                return Err(52);
            }
        }
    }
    Ok(())
}

async fn catalog(client: &Client) -> Result<(), u8> {
    let mut res = client
        .get(MODELS)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| 30u8)?;
    check_status(&res)?;
    if media_class(res.headers().get(header::CONTENT_TYPE)) != b'J' {
        return Err(51);
    }
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| 31u8)? {
        if data.len() + chunk.len() > 16 * MIB {
            return Err(32);
        }
        data.extend_from_slice(&chunk);
    }
    if !available(&serde_json::from_slice(&data).map_err(|_| 33u8)?) {
        return Err(34);
    }
    Ok(())
}

// A response starts with its media class. A big-endian byte count
// precedes each chunk. Zero denotes EOF. The gateway validates the entire
// SSE response before releasing any bytes to the actor.
async fn forward(client: &Client, data: Vec<u8>, output: &mut impl Write) -> Result<(), u8> {
    if !permitted(&data) {
        return Err(35);
    }
    let mut res = client
        .post(RESPONSES)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "text/event-stream")
        .body(data)
        .send()
        .await
        .map_err(|_| 36u8)?;
    check_status(&res)?;
    check_model(res.headers())?;
    output
        .write_all(&[media_class(res.headers().get(header::CONTENT_TYPE))])
        .and_then(|_| output.flush())
        .map_err(|_| 39u8)?;
    let mut size = 0;
    while let Some(chunk) = res.chunk().await.map_err(|_| 37u8)? {
        size += chunk.len();
        if size > 32 * MIB {
            return Err(38);
        }
        for part in chunk.chunks(65536) {
            output
                .write_all(&(part.len() as u32).to_be_bytes())
                .and_then(|_| output.write_all(part))
                .and_then(|_| output.flush())
                .map_err(|_| 39u8)?;
        }
    }
    if size == 0 {
        return Err(38);
    }
    output
        .write_all(&[0; 4])
        .and_then(|_| output.flush())
        .map_err(|_| 39u8)
}

// Some older sessions have no account-grant owner revision. Bind the
// complete login headers instead, including the selected workspace. Even
// credential rotation stops this one-shot client. Never log either map.
async fn unchanged(manager: &AuthManager, expected: &header::HeaderMap) -> Result<(), u8> {
    manager.reload_with_cached_auth().await.map_err(|_| 20u8)?;
    let Some(current @ CodexAuth::Chatgpt(_)) = manager.auth_cached() else {
        return Err(12);
    };
    if current.is_fedramp_account() {
        return Err(13);
    }
    let observed = auth_provider_from_auth(&current)
        .to_auth_headers()
        .map_err(|_| 14u8)?;
    if observed != *expected {
        return Err(21);
    }
    Ok(())
}

fn read_frame(input: &mut impl Read, sent: usize) -> Result<Option<Vec<u8>>, u8> {
    let mut length = [0; 4];
    input.read_exact(&mut length).map_err(|_| 18u8)?;
    let n = u32::from_be_bytes(length) as usize;
    if n == 0 {
        return Ok(None);
    }
    if sent >= 64 || n > 16 * MIB {
        return Err(19);
    }
    let mut data = vec![0; n];
    input.read_exact(&mut data).map_err(|_| 18u8)?;
    Ok(Some(data))
}

async fn run() -> Result<(), u8> {
    let mut args = std::env::args_os().skip(1);
    let flag = args.next().ok_or(10u8)?;
    if (flag != "--check" && flag != "--gateway") || args.next().is_some() {
        return Err(10);
    }
    let home = PathBuf::from(std::env::var_os("HOME").ok_or(11u8)?).join(".codex");
    let factory = HttpClientFactory::new(OutboundProxyPolicy::ReqwestDefault);
    let manager = AuthManager::new(
        home,
        false,
        AuthCredentialsStoreMode::File,
        None,
        None,
        Default::default(),
        AuthRouteConfig::from_http_client_factory(factory),
    )
    .await;
    // No refresh, fallback, workspace switching or manual token parsing.
    let Some(auth @ CodexAuth::Chatgpt(_)) = manager.auth_cached() else {
        return Err(12);
    };
    if auth.is_fedramp_account() {
        return Err(13);
    }
    manager
        .restrict_auth_modes(vec![auth.auth_mode()])
        .map_err(|_| 20u8)?;
    let mut login = auth_provider_from_auth(&auth)
        .to_auth_headers()
        .map_err(|_| 14u8)?;
    login
        .get_mut(header::AUTHORIZATION)
        .ok_or(15u8)?
        .set_sensitive(true);
    unchanged(&manager, &login).await?;
    let mut headers = default_client::default_headers();
    headers.extend(login.clone());
    headers.insert("version", header::HeaderValue::from_static("0.178.0"));
    let client = Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|_| 16u8)?;
    catalog(&client).await?;
    if flag == "--check" {
        return Ok(());
    }
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    output
        .write_all(b"m7-v2\n")
        .and_then(|_| output.flush())
        .map_err(|_| 17u8)?;
    // Keep the gateway bound at the cap so the supervisor can finish
    // observation-only scans. A 65th nonempty frame is never dispatched.
    for sent in 0..=64 {
        let Some(data) = read_frame(&mut input, sent)? else {
            return Ok(());
        };
        unchanged(&manager, &login).await?;
        forward(&client, data, &mut output).await?;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    std::panic::set_hook(Box::new(|_| {}));
    codex_utils_rustls_provider::ensure_rustls_crypto_provider();
    ExitCode::from(run().await.err().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn header_diagnostics_discard_parameters_and_unrecognized_values() {
        assert_eq!(media_class(None), b'M');
        for (mime, expected) in [
            ("Text/Event-Stream ; charset=utf-8", b'E'),
            ("Application/JSON", b'J'),
            ("text/plain; private=withheld", b'P'),
            ("text/html", b'H'),
            ("application/octet-stream", b'B'),
            ("application/withheld", b'O'),
        ] {
            assert_eq!(
                media_class(Some(&header::HeaderValue::from_static(mime))),
                expected
            );
        }
    }

    #[test]
    fn a_conflicting_http_model_blocks_the_body() {
        let mut headers = header::HeaderMap::new();
        assert_eq!(check_model(&headers), Ok(()));
        headers.insert("openai-model", MODEL.parse().unwrap());
        headers.insert(
            "X-OpenAI-Model",
            format!("{MODEL}-2026-10-10").parse().unwrap(),
        );
        assert_eq!(check_model(&headers), Ok(()));
        for other in ["different", "gpt-6.2-sol-2026-12-xy", "gpt-6.2-sol-extra"] {
            let mut conflict = headers.clone();
            conflict.append("OpenAI-Model", other.parse().unwrap());
            assert_eq!(check_model(&conflict), Err(52));
        }
    }

    #[test]
    fn frames_are_bounded_before_reading_or_forwarding_the_body() {
        let frame = &[0, 0, 0, 1, 42][..];
        assert_eq!(read_frame(&mut &frame[..], 63), Ok(Some(vec![42])));
        assert_eq!(read_frame(&mut &frame[..], 64), Err(19));
        assert_eq!(read_frame(&mut &[0, 0, 0, 0][..], 64), Ok(None));
        assert_eq!(read_frame(&mut &[0, 0, 0, 1][..], 0), Err(18));
        assert_eq!(read_frame(&mut &[1, 0, 0, 1][..], 0), Err(19));
    }

    #[test]
    fn catalog_and_request_lock() {
        let entry = json!({"slug": MODEL, "visibility":"list", "supported_reasoning_levels":[{"effort":"medium"}]});
        assert!(available(&json!({"models":[entry]})));
        assert!(!available(&json!({"models":[]})));
        let request = json!({"model":MODEL,"stream":true,"store":false,"input":[],
            "reasoning":{"effort":"medium"}});
        assert!(permitted(request.to_string().as_bytes()));
        for (field, value) in [
            ("model", json!("other")),
            ("stream", json!(false)),
            ("store", json!(true)),
            ("reasoning", json!({"effort":"high"})),
            ("background", json!(true)),
            ("conversation", json!("prior")),
            ("previous_response_id", json!("remote")),
        ] {
            let mut bad = request.clone();
            bad[field] = value;
            assert!(!permitted(bad.to_string().as_bytes()));
        }
    }
}
