//! Test harness for the iDevGames browser suite.
//!
//! Each test gets a fresh temporary database, a real `idevgames serve` process
//! bound to `127.0.0.1:0`, and a local GitHub OAuth stub. Nothing talks to the
//! live internet: the app's `GH_*_URL` variables point at the stub.

use std::{
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use idevgames::{
    db,
    models::{GithubUserRecord, Permission, Snippet, User, snippets::SnippetInput},
};
use serde_json::json;
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    process::{Child, Command},
    time::timeout,
};

/// Fixed development secret: the cookie key this harness and the server share.
pub const TEST_SECRET: &str = "aGVsbG8gd29ybGQgdGhpcyBpcyBhIHRlc3Qgc2VjcmV0IGZvciBjb29raWVz";

/// The GitHub identity the stub reports for the seeded admin.
pub const ADMIN_GITHUB_ID: i64 = 101;
pub const ADMIN_LOGIN: &str = "editor";

/// A running application plus the data it serves.
pub struct TestApp {
    pub base_url: String,
    pub db: toasty::Db,
    _dir: TempDir,
    _assets: PathBuf,
    child: Child,
    stub: GithubStub,
}

impl TestApp {
    /// Creates the database, seeds it, starts the GitHub stub, then starts the
    /// real server process and waits for its readiness line.
    pub async fn start() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let database = dir.path().join("app.sqlite");
        let db = db::open(&format!("sqlite:{}", database.display()), 2)
            .await
            .expect("open database");
        db::migrate(&db).await.expect("migrate database");
        seed(&db).await;

        let stub = GithubStub::start().await;
        let assets = assets_dir();
        let mut child = Command::new(binary_path())
            .arg("serve")
            .env("DATABASE_URL", format!("sqlite:{}", database.display()))
            .env("IDG_MAXDBCONNS", "2")
            .env("IDG_ADDRESS", "127.0.0.1")
            .env("IDG_PORT", "0")
            .env("IDG_COOKIE_SECRET", TEST_SECRET)
            .env("IDG_ASSETS_DIR", &assets)
            .env("GH_CLIENT_ID", "test-client")
            .env("GH_CLIENT_SECRET", "test-secret")
            .env("GH_AUTHORIZE_URL", stub.url("/login/oauth/authorize"))
            .env("GH_TOKEN_URL", stub.url("/login/oauth/access_token"))
            .env("GH_USER_URL", stub.url("/user"))
            .env("RUST_LOG", "warn")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("start the server binary");

        let base_url = wait_for_ready(&mut child).await;
        stub.set_callback_base(&base_url);
        Self {
            base_url,
            db,
            _dir: dir,
            _assets: assets,
            child,
            stub,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub fn stub(&self) -> &GithubStub {
        &self.stub
    }

    /// Stops the server and reaps it.
    pub async fn stop(mut self) {
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        // The child is killed on drop by `kill_on_drop`; this is a safety net
        // for a test that panics before `stop`.
        let _ = self.child.start_kill();
    }
}

async fn seed(db: &toasty::Db) {
    let mut writer = db.clone();
    let admin = User::create_local(&mut writer).await.unwrap();
    let reader = User::create_local(&mut writer).await.unwrap();
    Permission::grant_permission(&mut writer, admin.id, "admin")
        .await
        .unwrap();
    for (github_id, user_id, login) in [
        (ADMIN_GITHUB_ID, admin.id, ADMIN_LOGIN),
        (200, reader.id, "reader"),
    ] {
        GithubUserRecord::create()
            .id(github_id)
            .user_id(user_id)
            .login(login)
            .avatar_url("https://example.com/avatar.png")
            .html_url("https://github.com/x")
            .exec(&mut writer)
            .await
            .unwrap();
    }

    // Deterministic fixtures: six public links (two pages of five/one), one
    // hidden link, and one uDevGames link.
    for day in 1..=6 {
        snippet(&mut writer, "links", &format!("Article {day}"), false, day).await;
    }
    snippet(&mut writer, "links", "Secret link", true, 9).await;
    snippet(&mut writer, "udevgames", "Dogpile jam", false, 1).await;
}

async fn snippet(
    db: &mut toasty::Db,
    taxonomy: &str,
    title: &str,
    hidden: bool,
    day: u8,
) -> Snippet {
    Snippet::create_snippet(
        db,
        1,
        SnippetInput {
            taxonomy: taxonomy.into(),
            hidden,
            title: title.into(),
            icon: "safari.png".into(),
            shared_by: "Author".into(),
            shared_on: format!("2024-01-{day:02}T00:00:00Z").parse().unwrap(),
            summary: format!("Summary for {title}"),
            description: String::new(),
            href: format!("https://example.com/{day}"),
        },
    )
    .await
    .unwrap()
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("package is inside the repository")
        .to_path_buf()
}

fn binary_path() -> PathBuf {
    let path = workspace_root().join("target/debug/idevgames");
    assert!(
        path.is_file(),
        "{} is missing; run `cargo build` (and `topcoat asset bundle`) first",
        path.display()
    );
    path
}

fn assets_dir() -> PathBuf {
    let path = workspace_root().join("target/debug/assets");
    assert!(
        path.join("manifest.toml").is_file(),
        "{} has no bundle manifest; run `topcoat asset bundle` first",
        path.display()
    );
    path
}

/// Reads the readiness line from the child's stdout, with a bounded wait.
async fn wait_for_ready(child: &mut Child) -> String {
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let mut lines = BufReader::new(stdout).lines();
    let log = Arc::new(std::sync::Mutex::new(String::new()));

    // Keep draining stderr so a chatty process cannot block on a full pipe.
    let stderr_log = log.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            stderr_log.lock().unwrap().push_str(&line);
            stderr_log.lock().unwrap().push('\n');
        }
    });

    let find = async {
        while let Ok(Some(line)) = lines.next_line().await {
            log.lock().unwrap().push_str(&line);
            log.lock().unwrap().push('\n');
            if let Some(address) = line.strip_prefix("listening on http://").map(str::trim) {
                return address.to_owned();
            }
        }
        panic!(
            "server exited before reporting readiness:\n{}",
            log.lock().unwrap()
        );
    };

    match timeout(Duration::from_secs(20), find).await {
        Ok(address) => format!("http://{address}"),
        Err(_) => panic!(
            "server did not report readiness in time:\n{}",
            log.lock().unwrap()
        ),
    }
}

/// A small HTTP server standing in for GitHub's OAuth endpoints.
pub struct GithubStub {
    base_url: String,
    /// The application origin the callback should land on.
    callback_base: Arc<std::sync::Mutex<String>>,
    /// When set, authorize redirects with a state the app did not issue.
    pub tamper_state: Arc<AtomicBool>,
    /// When set, the token exchange fails like an OAuth error response.
    pub fail_token: Arc<AtomicBool>,
}

impl GithubStub {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let tamper_state = Arc::new(AtomicBool::new(false));
        let fail_token = Arc::new(AtomicBool::new(false));

        let tamper = tamper_state.clone();
        let fail = fail_token.clone();
        let callback_base = Arc::new(std::sync::Mutex::new(String::new()));
        let callback = callback_base.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let tamper = tamper.clone();
                let fail = fail.clone();
                let callback = callback.clone();
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 16 * 1024];
                    let read = stream.read(&mut buffer).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&buffer[..read]).to_string();
                    let mut parts = request.lines().next().unwrap_or("").split_whitespace();
                    let method = parts.next().unwrap_or("");
                    let target = parts.next().unwrap_or("/");
                    let path = target.split('?').next().unwrap_or("/");

                    let (status, content_type, body) = match (method, path) {
                        ("GET", "/login/oauth/authorize") => {
                            let query = query_pairs(target);
                            let state = if tamper.load(Ordering::SeqCst) {
                                "tampered-state".to_owned()
                            } else {
                                query
                                    .iter()
                                    .find(|(key, _)| key == "state")
                                    .map(|(_, value)| value.clone())
                                    .unwrap_or_default()
                            };
                            let code = query
                                .iter()
                                .find(|(key, _)| key == "code")
                                .map(|(_, value)| value.clone())
                                .unwrap_or_else(|| "known-code".to_owned());
                            let app_base = callback.lock().unwrap().clone();
                            assert!(!app_base.is_empty(), "callback base must be set first");
                            let location = format!(
                                "{app_base}/github_callback?code={code}&state={state}"
                            );
                            (
                                "302 Found",
                                "text/plain",
                                format!("Location: {location}\r\n"),
                            )
                        }
                        ("POST", "/login/oauth/access_token") => {
                            if fail.load(Ordering::SeqCst) {
                                (
                                    "200 OK",
                                    "application/json",
                                    json!({"error": "bad_verification_code", "error_description": "stub failure"}).to_string(),
                                )
                            } else {
                                (
                                    "200 OK",
                                    "application/json",
                                    json!({"access_token": "stub-token", "token_type": "bearer", "scope": "read:user"}).to_string(),
                                )
                            }
                        }
                        ("GET", "/user") => {
                            // The token endpoint returns a different identity
                            // for `unknown-code`, exercised by the unknown-user test.
                            let login_header = request
                                .lines()
                                .find(|line| line.to_ascii_lowercase().starts_with("authorization:"))
                                .unwrap_or("")
                                .to_owned();
                            let _ = login_header;
                            (
                                "200 OK",
                                "application/json",
                                json!({
                                    "id": ADMIN_GITHUB_ID,
                                    "login": ADMIN_LOGIN,
                                    "avatar_url": "https://example.com/avatar.png",
                                    "html_url": "https://github.com/editor"
                                })
                                .to_string(),
                            )
                        }
                        ("GET", path) if path.starts_with("/unknown/user") => {
                            ("200 OK", "application/json", json!({"id": 9999, "login": "stranger", "avatar_url": "x", "html_url": "x"}).to_string())
                        }
                        _ => ("404 Not Found", "text/plain", "not found".to_owned()),
                    };

                    let response = if status == "302 Found" {
                        format!(
                            "HTTP/1.1 {status}\r\n{body}Content-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                    } else {
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                    };
                    let _ = stream.write_all(response.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });

        Self {
            base_url,
            callback_base,
            tamper_state,
            fail_token,
        }
    }

    pub fn set_callback_base(&self, base: &str) {
        *self.callback_base.lock().unwrap() = base.to_owned();
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }
}

fn query_pairs(target: &str) -> Vec<(String, String)> {
    target
        .split_once('?')
        .map(|(_, query)| form_pairs(query))
        .unwrap_or_default()
}

fn form_pairs(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (decode(key), decode(value)))
        .collect()
}

fn decode(value: &str) -> String {
    let bytes = value.replace('+', " ");
    let mut out = String::with_capacity(bytes.len());
    let mut chars = bytes.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let high = chars.next().unwrap_or(b'0');
            let low = chars.next().unwrap_or(b'0');
            let hex = [high, low];
            if let Ok(text) = std::str::from_utf8(&hex)
                && let Ok(byte) = u8::from_str_radix(text, 16)
            {
                out.push(byte as char);
                continue;
            }
        }
        out.push(byte as char);
    }
    out
}
