//! Optional local OTLP/HTTP receiver.
//!
//! Disabled by default, bound to `127.0.0.1` only, authenticated with a
//! per-session bearer token, with request size and rate limits. Request
//! parsing, limits and status live in `codecursor_runtime::receiver`; this
//! module owns the socket loop and the session lifecycle. The receiver is only
//! ever started by an explicit command, and stops on request or application
//! exit.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use codecursor_app::runtime::DuplicatePolicy;
use codecursor_app::AppService;
use codecursor_runtime::receiver::{
    generate_token, parse_request, response, validate, within_rate_limit, ReceiverError,
    ReceiverStatus, MAX_REQUEST_BYTES,
};

const HEADER_LIMIT: usize = 64 * 1024;

/// Counters shared between the socket thread and the commands.
#[derive(Default)]
pub struct ReceiverShared {
    requests: AtomicU64,
    accepted: AtomicU64,
    rejected: AtomicU64,
    spans: AtomicU64,
    last_status: Mutex<Option<String>>,
}

impl ReceiverShared {
    fn record(&self, counter: &AtomicU64, amount: u64) {
        counter.fetch_add(amount, Ordering::Relaxed);
    }

    fn status(&self, address: SocketAddr, token: &str) -> ReceiverStatus {
        let mut status = ReceiverStatus {
            running: true,
            address: Some(address.to_string()),
            port: Some(address.port()),
            token: Some(token.to_string()),
            requests: self.requests.load(Ordering::Relaxed),
            accepted: self.accepted.load(Ordering::Relaxed),
            rejected: self.rejected.load(Ordering::Relaxed),
            spans: self.spans.load(Ordering::Relaxed),
            last_status: self.last_status.lock().ok().and_then(|value| value.clone()),
            exporter: Vec::new(),
        };
        if let Some(environment) = status.exporter_environment() {
            status.exporter = environment;
        }
        status
    }

    fn note(&self, message: impl Into<String>) {
        if let Ok(mut value) = self.last_status.lock() {
            *value = Some(message.into());
        }
    }
}

/// One running receiver.
pub struct ReceiverSession {
    address: SocketAddr,
    token: String,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
    shared: Arc<ReceiverShared>,
}

impl ReceiverSession {
    fn status(&self) -> ReceiverStatus {
        self.shared.status(self.address, &self.token)
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for ReceiverSession {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Managed receiver state.
#[derive(Default)]
pub struct ReceiverManager {
    session: Mutex<Option<ReceiverSession>>,
}

impl ReceiverManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts a session, stopping a previous one first.
    pub fn start(
        &self,
        database_path: PathBuf,
        repository_id: i64,
        port: Option<u16>,
    ) -> Result<ReceiverStatus, String> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| "the receiver state is unavailable".to_string())?;
        if let Some(mut existing) = session.take() {
            existing.stop();
        }
        let listener = TcpListener::bind(("127.0.0.1", port.unwrap_or(0)))
            .map_err(|error| format!("cannot listen on 127.0.0.1: {error}"))?;
        let address = listener
            .local_addr()
            .map_err(|error| format!("cannot read the listening address: {error}"))?;
        let token = generate_token();
        let shared = Arc::new(ReceiverShared::default());
        let stop = Arc::new(AtomicBool::new(false));
        let join = {
            let shared = shared.clone();
            let stop = stop.clone();
            let token = token.clone();
            std::thread::spawn(move || serve(listener, stop, shared, database_path, repository_id, token, address))
        };
        *session = Some(ReceiverSession {
            address,
            token,
            stop,
            join: Some(join),
            shared,
        });
        Ok(session.as_ref().map(ReceiverSession::status).expect("just set"))
    }

    /// Stops the current session, if any.
    pub fn stop(&self) -> Result<ReceiverStatus, String> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| "the receiver state is unavailable".to_string())?;
        if let Some(mut existing) = session.take() {
            existing.stop();
        }
        Ok(ReceiverStatus::stopped())
    }

    /// The current status, without pretending to listen when stopped.
    pub fn status(&self) -> Result<ReceiverStatus, String> {
        let session = self
            .session
            .lock()
            .map_err(|_| "the receiver state is unavailable".to_string())?;
        Ok(session
            .as_ref()
            .map(ReceiverSession::status)
            .unwrap_or_else(ReceiverStatus::stopped))
    }
}

fn reject(stream: &mut TcpStream, shared: &ReceiverShared, error: &ReceiverError) {
    shared.record(&shared.rejected, 1);
    shared.note(error.to_string());
    let _ = stream.write_all(response(error.status(), &error.to_string()).as_bytes());
}

#[allow(clippy::too_many_arguments)]
fn serve(
    listener: TcpListener,
    stop: Arc<AtomicBool>,
    shared: Arc<ReceiverShared>,
    database_path: PathBuf,
    repository_id: i64,
    token: String,
    address: SocketAddr,
) {
    let Ok(service) = AppService::open(&database_path) else {
        shared.note("the index database could not be opened");
        return;
    };
    let _ = listener.set_nonblocking(true);
    let mut window = Instant::now();
    let mut count = 0u32;
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) => handle(
                stream,
                &service,
                &shared,
                repository_id,
                &token,
                &mut window,
                &mut count,
            ),
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break,
        }
    }
    let accepted = shared.accepted.load(Ordering::Relaxed) as u32;
    let rejected = shared.rejected.load(Ordering::Relaxed) as u32;
    let spans = shared.spans.load(Ordering::Relaxed) as u32;
    let _ = service.runtime().record_receiver_session(
        repository_id,
        &address.to_string(),
        accepted,
        rejected,
        spans,
    );
}

fn handle(
    mut stream: TcpStream,
    service: &AppService,
    shared: &ReceiverShared,
    repository_id: i64,
    token: &str,
    window: &mut Instant,
    count: &mut u32,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut head: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 8192];
    while head.len() < HEADER_LIMIT {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                head.extend_from_slice(&buffer[..read]);
                if head.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => return,
        }
    }
    shared.record(&shared.requests, 1);
    let text = String::from_utf8_lossy(&head).to_string();
    let (head_text, rest) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let request = match parse_request(head_text) {
        Ok(request) => request,
        Err(error) => return reject(&mut stream, shared, &error),
    };
    if window.elapsed() >= Duration::from_secs(60) {
        *window = Instant::now();
        *count = 0;
    }
    if !within_rate_limit(*window, *count) {
        return reject(&mut stream, shared, &ReceiverError::RateLimited);
    }
    *count += 1;
    if let Err(error) = validate(&request, token) {
        return reject(&mut stream, shared, &error);
    }
    let length = request.content_length.unwrap_or(0) as usize;
    if length as u64 > MAX_REQUEST_BYTES {
        return reject(
            &mut stream,
            shared,
            &ReceiverError::TooLarge(length as u64),
        );
    }
    let mut body = rest.as_bytes().to_vec();
    body.truncate(length.min(rest.len()));
    while body.len() < length {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => body.extend_from_slice(&buffer[..read]),
            Err(_) => break,
        }
    }
    if body.len() < length {
        return reject(
            &mut stream,
            shared,
            &ReceiverError::Malformed("the body ended early".to_string()),
        );
    }
    let payload = String::from_utf8_lossy(&body).to_string();
    let name = format!("receiver {}", shared.accepted.load(Ordering::Relaxed) + 1);
    match service.import_runtime_text(
        repository_id,
        &payload,
        Some(&name),
        "receiver",
        DuplicatePolicy::Skip,
    ) {
        Ok(view) => {
            let spans = if view.skipped { 0 } else { u64::from(view.dataset.span_count) };
            shared.record(&shared.accepted, 1);
            shared.record(&shared.spans, spans);
            shared.note(format!("accepted: {spans} spans"));
            let _ = stream.write_all(response(202, "accepted").as_bytes());
        }
        Err(error) => {
            let message = error.to_string();
            shared.record(&shared.rejected, 1);
            shared.note(message.clone());
            let _ = stream.write_all(response(400, &message).as_bytes());
        }
    }
}
