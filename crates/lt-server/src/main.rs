//! `lt-server`: LanguageTool's `/v2` HTTP API over the engine. One worker
//! thread per core answers `POST/GET /v2/check` (form-encoded or query
//! parameters) and `GET /v2/languages`; the engines are loaded once and
//! shared.

mod params;
mod typography;
mod v2;

use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;

use lt_engine::api::{Engine, Language, Match};
use tiny_http::{Header, Method, Request, Response, Server};

/// A loaded language with the codes the API accepts for it.
struct Loaded {
    engine: Arc<Engine>,
    /// `en-US` / `fr`, what the response reports and what `language=`
    /// matches (`en` resolves to the default variant).
    long_code: &'static str,
}

struct Server_ {
    languages: BTreeMap<&'static str, Loaded>,
}

impl Server_ {
    /// Look up a loaded language by the request's `language` parameter:
    /// `en` resolves to the default variant (`en-US`), as
    /// `Languages.getLanguageForShortCode` does.
    fn get(&self, code: &str) -> Option<&Loaded> {
        let code = code.trim();
        self.languages.get(code).or_else(|| {
            let short = code.split('-').next()?;
            self.languages.values().find(|l| l.long_code.starts_with(short))
        })
    }
}

/// The data directory holds one language each (`data/en`, `data/fr`), or is
/// itself a language directory.
fn discover(data: &PathBuf) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if Engine::load(data).is_ok() && data.join("english.dict").exists()
        || data.join("french.dict").exists()
        || data.join("lt").join("french.dict").exists()
    {
        dirs.push(data.clone());
    } else if let Ok(entries) = std::fs::read_dir(data) {
        let mut sub: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        sub.sort();
        dirs.extend(sub);
    }
    dirs
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut data = PathBuf::from("data");
    let mut port = 8081u16;
    let mut host = "127.0.0.1".to_string();
    let mut picky_default = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--data" => data = PathBuf::from(args.next().expect("--data DIR")),
            "--port" => port = args.next().expect("--port N").parse().expect("port"),
            "--host" => host = args.next().expect("--host ADDR"),
            "--public" => host = "0.0.0.0".to_string(),
            "--picky" => picky_default = true,
            "-h" | "--help" => {
                println!("lt-server [--data DIR] [--port N] [--host ADDR] [--public] [--picky]");
                return;
            }
            other => {
                eprintln!("lt-server: unknown argument {other}");
                std::process::exit(2);
            }
        }
    }

    let mut languages = BTreeMap::new();
    for dir in discover(&data) {
        let engine = match Engine::load(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        let (_, long) = v2::language_name_code(engine.language());
        println!("lt-server: loaded {} from {}", long, dir.display());
        languages.insert(
            long,
            Loaded {
                engine: Arc::new(engine),
                long_code: long,
            },
        );
    }
    if languages.is_empty() {
        eprintln!("lt-server: no language data under {}", data.display());
        std::process::exit(1);
    }

    let server = match Server::http((host.as_str(), port)) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("lt-server: cannot listen on {host}:{port}: {e}");
            std::process::exit(1);
        }
    };
    println!("lt-server: listening on {host}:{port} ({})", languages.keys().cloned().collect::<Vec<_>>().join(", "));

    let state = Arc::new(Server_ { languages });
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).max(2);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let server = server.clone();
        let state = state.clone();
        let picky_default = picky_default;
        handles.push(std::thread::spawn(move || loop {
            match server.recv() {
                Ok(request) => handle(&state, request, picky_default),
                Err(_) => break,
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
}

fn cors() -> Header {
    Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap()
}

fn json_header() -> Header {
    Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap()
}

fn answer(mut request: Request, status: u16, content_type: &str, body: String) {
    let ok = status < 400;
    if ok {
        let response = Response::from_string(body)
            .with_status_code(status)
            .with_header(json_header())
            .with_header(cors());
        let _ = request.respond(response);
    } else {
        // Errors are plain text, as `LanguageToolHttpHandler.sendError`.
        let _ = content_type;
        let _ = request.respond(
            Response::from_string(body)
                .with_status_code(status)
                .with_header(cors()),
        );
    }
}

fn handle(state: &Server_, mut request: Request, picky_default: bool) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let (path, query) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (url.clone(), String::new()),
    };

    if method == Method::Options {
        let response = Response::empty(200)
            .with_header(cors())
            .with_header(Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"GET, POST, OPTIONS"[..]).unwrap())
            .with_header(Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type"[..]).unwrap());
        let _ = request.respond(response);
        return;
    }

    match path.as_str() {
        "/v2/languages" => {
            let codes: Vec<Language> = state.languages.values().map(|l| l.engine.language()).collect();
            answer(request, 200, "application/json", v2::languages_json(&codes));
        }
        "/v2/check" => {
            let mut form = params::parse(&query);
            if method == Method::Post {
                let mut body = String::new();
                let _ = request.as_reader().read_to_string(&mut body);
                form.extend(params::parse(&body));
            }
            check(state, request, form, picky_default);
        }
        "/" => answer(
            request,
            400,
            "text/plain",
            "Error: Missing arguments for LanguageTool API. Please see https://languagetool.org/api/v2/".to_string(),
        ),
        other => answer(
            request,
            404,
            "text/plain",
            format!("Error: Unsupported action: '{}'. Please see https://languagetool.org/api/v2/", other.trim_start_matches("/v2/")),
        ),
    }
}

fn bad_request(request: Request, message: &str) {
    answer(request, 400, "text/plain", format!("Error: {message}"));
}

fn check(state: &Server_, request: Request, form: Vec<(String, String)>, picky_default: bool) {
    let get = |name: &str| form.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());

    let Some(text) = get("text") else {
        return bad_request(request, "Missing 'text' or 'data' parameter");
    };
    let Some(lang) = get("language") else {
        return bad_request(request, "Missing 'language' parameter");
    };
    let Some(loaded) = state.get(lang) else {
        return bad_request(request, &format!("Language not found: {lang}"));
    };
    let picky = match get("level") {
        Some("picky") => true,
        Some("default") | None => picky_default,
        Some(other) => return bad_request(request, &format!("Invalid level: {other}")),
    };

    let mut matches: Vec<Match> = loaded.engine.check(text, true);
    if !picky {
        // `isRuleActiveForLevelAndToneTags` at the default level: the rules
        // tagged `picky` do not run.
        matches.retain(|m| !loaded.engine.is_picky(&m.full_rule_id));
    }
    answer(request, 200, "application/json", v2::check_response(&loaded.engine, text, &matches));
}
