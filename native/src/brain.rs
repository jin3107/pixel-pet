//! Opt-in: lets an LLM (any OpenAI-compatible endpoint) pick the pet's next action and now and then a line to say.
//! Ported from brain.js. While it is cooling down, waiting, failing or off, the pet runs on its own.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use crate::http::{self, Url};
use crate::lang::{english, tr};
use crate::secret;
use crate::settings_file;

const COOLDOWN: Duration = Duration::from_secs(30);
const ERROR_BACKOFF: Duration = Duration::from_secs(5 * 60);
const SAY_COOLDOWN: Duration = Duration::from_secs(90);
const SAY_PERCENT: u64 = 30;
const TIMEOUT_MS: i32 = 8000;
const HISTORY: usize = 4;

/// Tray id, label, endpoint, model, reasoning effort.
pub const PROVIDERS: [(&str, &str, &str, &str, &str); 4] = [
    ("groq", "Groq", "https://api.groq.com/openai/v1/chat/completions", "openai/gpt-oss-20b", "low"),
    ("gemini", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions", "gemini-2.0-flash", ""),
    ("xai", "xAI (Grok)", "https://api.x.ai/v1/chat/completions", "grok-3-mini", ""),
    ("ollama", "Ollama (trên máy, không cần key)", "http://localhost:11434/v1/chat/completions", "qwen2.5:1.5b", ""),
];

const FILE: &str = "brain.txt";

#[derive(Clone, PartialEq, Debug)]
pub struct Model {
    pub endpoint: String,
    pub model: String,
    pub effort: String,
}

impl Model {
    pub fn default_provider() -> Model {
        let (_, _, endpoint, model, effort) = PROVIDERS[0];
        Model { endpoint: endpoint.into(), model: model.into(), effort: effort.into() }
    }

    fn parse(text: &str) -> Model {
        let mut result = Model::default_provider();
        for (key, value) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim().to_string();
            match key.trim() {
                "endpoint" => result.endpoint = value,
                "model" => result.model = value,
                "effort" => result.effort = value,
                _ => {}
            }
        }
        result
    }

    fn format(&self) -> String {
        format!("endpoint={}\r\nmodel={}\r\neffort={}\r\n", self.endpoint, self.model, self.effort)
    }

    pub fn load() -> Model {
        Model::parse(&settings_file::read(FILE).unwrap_or_default())
    }

    pub fn save(&self) {
        settings_file::write(FILE, &self.format());
    }

    pub fn choose(provider: usize) {
        let (_, _, endpoint, model, effort) = PROVIDERS[provider];
        settings_file::write(FILE, &Model { endpoint: endpoint.into(), model: model.into(), effort: effort.into() }.format());
    }

    pub fn target_host(&self) -> Option<String> {
        Url::parse(&self.endpoint).map(|url| url.host)
    }

    /// Where to send requests and with which key. Err says why it cannot be used.
    pub fn target(&self) -> Result<(Url, Option<String>), &'static str> {
        self.target_with(None)
    }

    /// The same, with a key that has not been saved yet.
    pub fn target_with(&self, typed: Option<String>) -> Result<(Url, Option<String>), &'static str> {
        let url = Url::parse(&self.endpoint).ok_or(tr("Địa chỉ endpoint không hợp lệ.", "The endpoint address is not valid."))?;
        if !url.secure && !url.is_local() {
            return Err(tr("Endpoint ngoài máy phải dùng https.", "An endpoint off this machine must use https."));
        }
        let key = typed.or_else(|| secret::key_for(&url.host));
        if key.is_none() && !url.is_local() {
            return Err(tr("Chưa có API key cho nhà cung cấp này.", "There is no API key for this provider yet."));
        }
        Ok((url, key))
    }
}

/// What the brain is told about the moment.
pub struct Context<'a> {
    pub name: &'a str,
    pub hour: u8,
    pub activity: &'a str,
    pub state: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Decision {
    pub state: &'static str,
    pub say: Option<String>,
}

fn prompt(context: &Context, states: &[&str], recent: &[&str], may_say: bool) -> serde_json::Value {
    let language = if english() { "English" } else { "Vietnamese" };
    let speech = if may_say {
        format!("\"say\" is required this turn: one short line in {language}, at most 10 words, in the voice of a dry, affectionate little pet. \
         Plain text only, no emoji. Only mention what the user is doing if \"User is currently\" names a real activity; \
         if it says other, stay generic (time of day, a small observation about yourself). Never guess apps or websites, \
         never invent objects, places or events, never give orders.")
    } else {
        "\"say\" must be null.".to_string()
    };
    let states = serde_json::json!(states);
    let system = format!(
        "You are the tiny brain of \"{}\", a crab pixel desktop pet. Pick what the pet does next. \
         Reply with JSON only: {{\"state\": <one of {states}>, \"say\": <string or null>}}. \
         Prefer variety and do not repeat your recent choices. {speech}",
        context.name
    );
    let recent = if recent.is_empty() { "none".into() } else { recent.join(", ") };
    let user = format!(
        "Time {}h. User is currently: {}. Pet is {}. Recent choices: {recent}.",
        context.hour, context.activity, context.state
    );
    serde_json::json!([{ "role": "system", "content": system }, { "role": "user", "content": user }])
}

fn parse(text: &str, states: &[&'static str], may_say: bool) -> Option<Decision> {
    let object = text.get(text.find('{')?..=text.rfind('}')?)?;
    let value: serde_json::Value = serde_json::from_str(object).ok()?;
    let state = *states.iter().find(|s| Some(**s) == value["state"].as_str())?;
    let say = value["say"].as_str().map(str::trim).filter(|s| may_say && !s.is_empty() && s.chars().count() <= 80);
    Some(Decision { state, say: say.map(String::from) })
}

/// One chat completion; the reply's text, or what went wrong.
fn chat(url: &Url, key: Option<&str>, model: &Model, messages: serde_json::Value) -> Result<String, String> {
    // Reasoning models spend part of this budget thinking before the JSON, so it needs headroom beyond the reply.
    let mut body = serde_json::json!({ "model": model.model, "messages": messages, "max_tokens": 400, "temperature": 1 });
    if !model.effort.is_empty() {
        body["reasoning_effort"] = model.effort.as_str().into();
    }
    let mut headers = String::from("Content-Type: application/json");
    if let Some(key) = key {
        headers += &format!("\r\nAuthorization: Bearer {key}");
    }
    let (status, reply) = http::send(url, &headers, Some(body.to_string().as_bytes()), false, TIMEOUT_MS)
        .ok_or(tr("Không kết nối được hoặc hết thời gian chờ.", "Could not connect, or timed out."))?;
    if status != 200 {
        let text: String = String::from_utf8_lossy(&reply).chars().take(200).collect();
        return Err(format!("HTTP {status} {text}"));
    }
    let reply: serde_json::Value = serde_json::from_slice(&reply).map_err(|_| tr("Phản hồi không phải JSON.", "The reply was not JSON."))?;
    Ok(reply["choices"][0]["message"]["content"].as_str().unwrap_or_default().into())
}

/// Tries the model as entered, for the test buttons.
pub fn test(model: &Model, typed: Option<String>) -> Result<(), String> {
    let (url, key) = model.target_with(typed).map_err(String::from)?;
    let message = serde_json::json!([{ "role": "user", "content": "Reply with the single word: ok" }]);
    chat(&url, key.as_deref(), model, message).map(drop)
}

#[derive(Default)]
pub struct Brain {
    reply: Option<Receiver<Option<Decision>>>,
    busy_until: Option<Instant>,
    said_at: Option<Instant>,
    recent: Vec<&'static str>,
}

impl Brain {
    /// Asks what to do next, unless a request is out or it is too soon.
    pub fn request(&mut self, context: Context, states: Vec<&'static str>, random: u64) {
        let now = Instant::now();
        if self.reply.is_some() || self.busy_until.is_some_and(|until| now < until) {
            return;
        }
        self.busy_until = Some(now + COOLDOWN);
        let model = Model::load();
        let Ok((url, key)) = model.target() else { return };
        // The odds are rolled here: asked for "about 1 in 5", a model just answers null every time.
        let may_say = self.said_at.is_none_or(|at| now - at >= SAY_COOLDOWN) && random % 100 < SAY_PERCENT;
        let messages = prompt(&context, &states, &self.recent, may_say);
        let (send, receive) = channel();
        std::thread::spawn(move || {
            let decision = chat(&url, key.as_deref(), &model, messages).ok().and_then(|text| parse(&text, &states, may_say));
            let _ = send.send(decision);
        });
        self.reply = Some(receive);
    }

    /// The answer, once it has arrived. A failure starts a longer pause.
    pub fn take(&mut self) -> Option<Decision> {
        let decision = match self.reply.as_ref()?.try_recv() {
            Ok(decision) => decision,
            Err(std::sync::mpsc::TryRecvError::Empty) => return None,
            Err(_) => None,
        };
        self.reply = None;
        match &decision {
            Some(decision) => {
                self.recent.push(decision.state);
                if self.recent.len() > HISTORY {
                    self.recent.remove(0);
                }
                if decision.say.is_some() {
                    self.said_at = Some(Instant::now());
                }
            }
            None => self.busy_until = Some(Instant::now() + ERROR_BACKOFF),
        }
        decision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn only_a_listed_state_is_accepted() {
        let states = ["idle", "jump"];
        let got = parse("sure: {\"state\":\"jump\",\"say\":\" Chào \"} ok", &states, true).unwrap();
        assert_eq!(got, Decision { state: "jump", say: Some("Chào".into()) });
        assert!(parse("{\"state\":\"jump\",\"say\":\"Chào\"}", &states, false).unwrap().say.is_none());
        assert!(parse("{\"state\":\"fly\"}", &states, true).is_none() && parse("no", &states, true).is_none());
    }

    /// Answers one request on this machine and hands back what it received.
    fn serve(status: &'static str, extra: &'static str, body: &'static str) -> (Url, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!("http://127.0.0.1:{}/v1/chat", listener.local_addr().unwrap().port())).unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            while !String::from_utf8_lossy(&request).contains("]}") && !String::from_utf8_lossy(&request).contains("\"temperature\":1}") {
                let read = socket.read(&mut chunk).unwrap();
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
            }
            write!(socket, "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        (url, server)
    }

    #[test]
    fn talks_to_a_server_with_the_key_in_the_header() {
        let (url, server) = serve("200 OK", "", r#"{"choices":[{"message":{"content":"ok"}}]}"#);
        let model = Model { endpoint: String::new(), model: "m".into(), effort: "low".into() };
        let reply = chat(&url, Some("test-key"), &model, serde_json::json!([{ "role": "user", "content": "hi" }]));
        assert_eq!(reply.unwrap(), "ok");
        let request = server.join().unwrap();
        assert!(request.starts_with("POST /v1/chat ") && request.contains("Authorization: Bearer test-key"));
        assert!(request.contains("\"reasoning_effort\":\"low\""));
    }

    #[test]
    fn a_redirect_is_not_followed() {
        let (url, server) = serve("307 Temporary Redirect", "Location: http://127.0.0.1:1/elsewhere\r\n", "");
        let model = Model { endpoint: String::new(), model: "m".into(), effort: String::new() };
        let reply = chat(&url, Some("test-key"), &model, serde_json::json!([]));
        assert!(reply.unwrap_err().starts_with("HTTP 307"));
        server.join().unwrap();
    }
}
