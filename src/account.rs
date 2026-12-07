use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

pub const SERVER: &str = "https://admin.warpzy.com";
pub const MANAGE: &str = "https://admin.warpzy.com/account";
pub const MANAGE_LABEL: &str = "admin.warpzy.com/account";
pub const SECURITY_NOTE: &str = "(this gives us so much more security for yourself and i)";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Linked {
    pub service: String,
    pub id: String,
    pub name: String,
    pub avatar: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    pub id: u64,
    pub email: String,
    pub username: String,
    pub name: String,
    pub bio: String,
    pub avatar: String,
    pub whitelisted: bool,
    pub why: String,
    pub links: Vec<Linked>,
    pub recovery: u32,
}

impl Account {
    pub fn linked(&self, service: &str) -> Option<&Linked> {
        self.links.iter().find(|link| link.service == service)
    }

    pub fn initial(&self) -> String {
        let source = if self.name.trim().is_empty() { &self.username } else { &self.name };
        source.trim().chars().next().map(|letter| letter.to_uppercase().collect()).unwrap_or_else(|| "?".to_string())
    }

    pub fn service_name(service: &str) -> &'static str {
        match service {
            "soundcloud" => "SoundCloud",
            "discord" | "filedump" => "Discord",
            _ => "Linked",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub account: Account,
}

/// What a password sign-in gives: a challenge for the authenticator code, or the session when
/// the account has no authenticator.
pub enum SignedIn {
    Code(String),
    Done(Session),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    SignedOut,
    Offline,
    Refused { message: String, code: String },
}

impl Fault {
    pub fn message(&self) -> String {
        match self {
            Fault::SignedOut => "Signed out".to_string(),
            Fault::Offline => "No connection".to_string(),
            Fault::Refused { message, .. } => message.clone(),
        }
    }

    pub fn code(&self) -> &str {
        match self {
            Fault::SignedOut => "signed_out",
            Fault::Offline => "offline",
            Fault::Refused { code, .. } => code,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkPreview {
    pub service: String,
    pub name: String,
    pub whitelists: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub draft: String,
    pub secret: String,
    pub uri: String,
    pub linked: Option<LinkPreview>,
}

pub struct SignUp<'a> {
    pub email: &'a str,
    pub username: &'a str,
    pub name: &'a str,
    pub password: &'a str,
    pub link: Option<(&'a str, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Client {
    pub program: &'static str,
    pub version: &'static str,
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout(Duration::from_secs(70)).build())
}

fn fault_of(error: ureq::Error) -> Fault {
    match error {
        ureq::Error::Status(status, response) => {
            let body: Value = response.into_json().unwrap_or(Value::Null);
            let code = body["code"].as_str().unwrap_or("").to_string();
            if status == 401 && code == "signed_out" {
                return Fault::SignedOut;
            }
            let message = body["error"].as_str().map(str::to_string).unwrap_or_else(|| format!("Server answered {status}"));
            Fault::Refused { message, code }
        }
        ureq::Error::Transport(_) => Fault::Offline,
    }
}

fn account_of(value: &Value) -> Result<Account, Fault> {
    serde_json::from_value(value["account"].clone()).map_err(|_| Fault::Refused { message: "Unreadable answer".to_string(), code: "unreadable".to_string() })
}

fn text_of(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or("").to_string()
}

impl Client {
    pub fn request(&self, method: &str, path: &str, token: Option<&str>) -> ureq::Request {
        let mut request = agent()
            .request(method, &format!("{SERVER}{path}"))
            .set("User-Agent", &format!("DayOnes/{} {}", self.program, self.version))
            .set("X-Program", self.program)
            .set("X-Program-Version", self.version);
        if let Some(token) = token {
            request = request.set("Authorization", &format!("Bearer {token}"));
        }
        request
    }

    fn post(&self, path: &str, token: Option<&str>, body: Value) -> Result<Value, Fault> {
        let response = self.request("POST", path, token).timeout(Duration::from_secs(25)).send_json(body).map_err(fault_of)?;
        response.into_json().map_err(|_| Fault::Offline)
    }

    fn get(&self, path: &str, token: &str) -> Result<Value, Fault> {
        let response = self.request("GET", path, Some(token)).timeout(Duration::from_secs(25)).call().map_err(fault_of)?;
        response.into_json().map_err(|_| Fault::Offline)
    }

    pub fn sign_up(&self, form: &SignUp) -> Result<Draft, Fault> {
        let mut body = json!({ "email": form.email, "username": form.username, "name": form.name, "password": form.password });
        if let Some((service, token)) = form.link {
            body["link"] = json!({ "service": service, "token": token });
        }
        let answer = self.post("/v1/signup", None, body)?;
        let linked = answer.get("linked").filter(|value| value.is_object()).map(|value| LinkPreview {
            service: text_of(value, "service"),
            name: text_of(value, "name"),
            whitelists: value["whitelists"].as_bool().unwrap_or(false),
        });
        Ok(Draft { draft: text_of(&answer, "draft"), secret: text_of(&answer, "secret"), uri: text_of(&answer, "uri"), linked })
    }

    pub fn confirm(&self, draft: &str, code: &str) -> Result<(Session, Vec<String>), Fault> {
        let answer = self.post("/v1/signup/confirm", None, json!({ "draft": draft, "code": code, "device": device() }))?;
        let recovery = answer["recovery"].as_array().map(|codes| codes.iter().filter_map(|code| code.as_str().map(str::to_string)).collect()).unwrap_or_default();
        Ok((Session { token: text_of(&answer, "token"), account: account_of(&answer)? }, recovery))
    }

    /// Makes the account without an authenticator: it then signs in with the password alone, and
    /// can add one later on the account page. No recovery codes come back.
    pub fn skip(&self, draft: &str) -> Result<(Session, Vec<String>), Fault> {
        let answer = self.post("/v1/signup/confirm", None, json!({ "draft": draft, "skip": true, "device": device() }))?;
        Ok((Session { token: text_of(&answer, "token"), account: account_of(&answer)? }, Vec::new()))
    }

    /// A challenge for the code, or, for an account without an authenticator, the session itself.
    pub fn sign_in(&self, email: &str, password: &str) -> Result<SignedIn, Fault> {
        let answer = self.post("/v1/signin", None, json!({ "email": email, "password": password, "device": device() }))?;
        let challenge = text_of(&answer, "challenge");
        if !challenge.is_empty() {
            return Ok(SignedIn::Code(challenge));
        }
        Ok(SignedIn::Done(Session { token: text_of(&answer, "token"), account: account_of(&answer)? }))
    }

    pub fn sign_in_code(&self, challenge: &str, code: &str) -> Result<Session, Fault> {
        let answer = self.post("/v1/signin/code", None, json!({ "challenge": challenge, "code": code, "device": device() }))?;
        Ok(Session { token: text_of(&answer, "token"), account: account_of(&answer)? })
    }

    pub fn me(&self, token: &str) -> Result<Account, Fault> {
        account_of(&self.get("/v1/me", token)?)
    }

    pub fn link(&self, token: &str, service: &str, outside_token: &str) -> Result<Account, Fault> {
        account_of(&self.post("/v1/link", Some(token), json!({ "service": service, "token": outside_token }))?)
    }

    pub fn sign_out(&self, token: &str) {
        let _ = self.post("/v1/signout", Some(token), json!({}));
    }
}

pub fn folder() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Library/Application Support/Day Ones");
    }
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("Day Ones")
}

fn session_path() -> PathBuf {
    folder().join("session")
}

pub fn load() -> Option<Session> {
    if crate::storage::sealed() {
        return None;
    }
    let sealed = std::fs::read(session_path()).ok()?;
    let plain = unseal(&sealed)?;
    let session: Session = serde_json::from_slice(&plain).ok()?;
    (session.token.len() == 43).then_some(session)
}

pub fn save(session: &Session) {
    if crate::storage::sealed() {
        return;
    }
    let Ok(plain) = serde_json::to_vec(session) else { return };
    if let Some(sealed) = seal(&plain) {
        let path = session_path();
        if crate::storage::write_atomically(&path, &sealed).is_ok() {
            restrict(&path);
        }
    }
}

pub fn forget() {
    if !crate::storage::sealed() {
        let _ = std::fs::remove_file(session_path());
    }
}

pub fn device() -> String {
    let system = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "Mac",
        "linux" => "Linux",
        other => other,
    };
    if crate::storage::sealed() {
        return format!("{system}, preview");
    }
    let path = folder().join("device");
    let kept = std::fs::read_to_string(&path).ok().map(|text| text.trim().to_string()).filter(|text| text.len() == 8 && text.chars().all(|letter| letter.is_ascii_hexdigit()));
    let id = kept.unwrap_or_else(|| {
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_nanos()).unwrap_or(0));
        hasher.write_u32(std::process::id());
        let made = format!("{:08x}", hasher.finish() as u32);
        let _ = crate::storage::write_atomically(&path, made.as_bytes());
        made
    });
    format!("{system}, {id}")
}

#[cfg(windows)]
mod protect {
    use std::ffi::c_void;

    #[repr(C)]
    struct Blob {
        size: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(input: *const Blob, description: *const u16, entropy: *const Blob, reserved: *const c_void, prompt: *const c_void, flags: u32, output: *mut Blob) -> i32;
        fn CryptUnprotectData(input: *const Blob, description: *mut *mut u16, entropy: *const Blob, reserved: *const c_void, prompt: *const c_void, flags: u32, output: *mut Blob) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }

    const UI_FORBIDDEN: u32 = 1;
    const ENTROPY: &[u8] = b"Day Ones session";

    fn run(bytes: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = Blob { size: bytes.len() as u32, data: bytes.as_ptr() as *mut u8 };
        let entropy = Blob { size: ENTROPY.len() as u32, data: ENTROPY.as_ptr() as *mut u8 };
        let mut output = Blob { size: 0, data: std::ptr::null_mut() };
        let done = unsafe {
            if protect {
                CryptProtectData(&input, std::ptr::null(), &entropy, std::ptr::null(), std::ptr::null(), UI_FORBIDDEN, &mut output)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), &entropy, std::ptr::null(), std::ptr::null(), UI_FORBIDDEN, &mut output)
            }
        };
        if done == 0 || output.data.is_null() {
            return None;
        }
        let result = unsafe { std::slice::from_raw_parts(output.data, output.size as usize).to_vec() };
        unsafe { LocalFree(output.data as *mut c_void) };
        Some(result)
    }

    pub fn seal(bytes: &[u8]) -> Option<Vec<u8>> {
        run(bytes, true)
    }

    pub fn unseal(bytes: &[u8]) -> Option<Vec<u8>> {
        run(bytes, false)
    }
}

#[cfg(windows)]
use protect::{seal, unseal};

#[cfg(not(windows))]
fn seal(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

#[cfg(not(windows))]
fn unseal(bytes: &[u8]) -> Option<Vec<u8>> {
    Some(bytes.to_vec())
}

#[cfg(unix)]
fn restrict(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict(_path: &std::path::Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_bytes_come_back() {
        let plain = br#"{"token":"x"}"#;
        let sealed = seal(plain).expect("seal");
        assert_eq!(unseal(&sealed).expect("unseal"), plain.to_vec());
        #[cfg(windows)]
        assert_ne!(sealed, plain.to_vec());
    }

    #[test]
    fn account_reads_a_server_answer() {
        let answer = json!({ "account": { "id": 4, "email": "a@b.c", "username": "owl", "name": "Night Owl", "whitelisted": true, "links": [{ "service": "soundcloud", "id": "101", "name": "night owl" }], "recovery": 9, "extra": 1 } });
        let account = account_of(&answer).expect("account");
        assert!(account.whitelisted);
        assert_eq!(account.linked("soundcloud").map(|link| link.id.as_str()), Some("101"));
        assert_eq!(account.initial(), "N");
    }

    #[test]
    fn faults_read_the_server_words() {
        let refused = Fault::Refused { message: "Wrong code".to_string(), code: "wrong_code".to_string() };
        assert_eq!(refused.message(), "Wrong code");
        assert_eq!(Fault::SignedOut.code(), "signed_out");
    }
}
