//! The proxy engine: HTTP forward proxy + HTTPS MITM, with mocks, breakpoints and repeat.
//! Independent of Tauri — it reports flow changes through an mpsc channel of `Event`s.

/// Language for user-facing messages produced by the engine (set from the UI).
pub mod i18n {
    use std::sync::atomic::{AtomicBool, Ordering};
    static VI: AtomicBool = AtomicBool::new(false);
    pub fn set_vi(v: bool) {
        VI.store(v, Ordering::Relaxed)
    }
    pub fn vi() -> bool {
        VI.load(Ordering::Relaxed)
    }
}

/// `tr!("English {x}", "Tiếng Việt {x}")` → String in the current UI language.
#[macro_export]
macro_rules! tr {
    ($en:literal, $vi:literal) => {
        if $crate::proxy::i18n::vi() { format!($vi) } else { format!($en) }
    };
}

pub mod ca;
pub mod flow;
pub mod rules;
pub mod sysproxy;

use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, anyhow};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, combinators::BoxBody};
use hyper::{
    HeaderMap, Method, Request, Response, StatusCode, Uri, Version,
    body::Incoming,
    header::{self, HeaderName, HeaderValue},
    server::conn::http1,
    service::service_fn,
    upgrade::OnUpgrade,
};
use hyper_rustls::HttpsConnector;
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::{TokioExecutor, TokioIo},
};
use parking_lot::{Mutex, RwLock};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};
use tokio_rustls::LazyConfigAcceptor;

use ca::Ca;
use flow::{EditedMessage, Flow, FlowStore, FlowSummary, Message, clamp_body, decode_body};
use rules::{Rule, RuleKind, glob, parse_header_lines};

pub type ResBody = BoxBody<Bytes, hyper::Error>;
type HttpClient = Client<HttpsConnector<HttpConnector>, Full<Bytes>>;

pub enum Event {
    Upsert(FlowSummary),
    Cleared,
}

pub enum BpAction {
    Continue(Option<EditedMessage>),
    Abort,
}

pub struct ReqData {
    pub method: Method,
    pub url: String,
    pub headers: HeaderMap,
    pub body: Bytes,
}

/// Where an inner request came from when served inside a CONNECT tunnel.
#[derive(Clone)]
struct Origin {
    scheme: &'static str,
    authority: Arc<str>,
}

pub struct ProxyState {
    pub store: FlowStore,
    pub rules: RwLock<Vec<Rule>>,
    pub bypass: RwLock<Vec<String>>,
    pub ca: Ca,
    pub recording: AtomicBool,
    pub ssl_enabled: AtomicBool,
    pub port: AtomicU16,
    failed_hosts: Mutex<HashSet<String>>,
    pending: Mutex<HashMap<u64, oneshot::Sender<BpAction>>>,
    client: HttpClient,
    events: mpsc::UnboundedSender<Event>,
    next_id: AtomicU64,
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl ProxyState {
    pub fn new(data_dir: &std::path::Path, events: mpsc::UnboundedSender<Event>) -> Result<Arc<Self>> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let ca = Ca::load_or_create(data_dir, provider.clone())?;

        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        for c in rustls_native_certs::load_native_certs().certs {
            let _ = roots.add(c);
        }
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let mut http = HttpConnector::new();
        http.enforce_http(false);
        http.set_nodelay(true);
        http.set_connect_timeout(Some(Duration::from_secs(15)));
        let https = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_or_http()
            .enable_http1()
            .wrap_connector(http);
        let client = Client::builder(TokioExecutor::new())
            .http1_title_case_headers(true)
            .pool_idle_timeout(Duration::from_secs(30))
            .build(https);

        Ok(Arc::new(Self {
            store: FlowStore::default(),
            rules: RwLock::new(Vec::new()),
            bypass: RwLock::new(Vec::new()),
            ca,
            recording: AtomicBool::new(true),
            ssl_enabled: AtomicBool::new(true),
            port: AtomicU16::new(0),
            failed_hosts: Mutex::new(HashSet::new()),
            pending: Mutex::new(HashMap::new()),
            client,
            events,
            next_id: AtomicU64::new(1),
            shutdown: Mutex::new(None),
        }))
    }

    // ------------------------------------------------------------ lifecycle

    pub async fn start(self: &Arc<Self>, port: u16) -> Result<()> {
        self.stop();
        let listener = TcpListener::bind(SocketAddr::from(([0, 0, 0, 0], port)))
            .await
            .with_context(|| crate::tr!("Cannot open port {port} (already in use?)", "Không mở được cổng {port} (đang bị dùng?)"))?;
        self.port.store(port, Ordering::Relaxed);
        let (tx, mut rx) = oneshot::channel::<()>();
        *self.shutdown.lock() = Some(tx);
        let st = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    acc = listener.accept() => {
                        let Ok((stream, peer)) = acc else { continue };
                        if !peer.ip().is_loopback() {
                            eprintln!("peek: connection from {peer}");
                        }
                        let _ = stream.set_nodelay(true);
                        let st = st.clone();
                        tokio::spawn(async move {
                            let svc = service_fn(move |req| handle(st.clone(), req, None));
                            let _ = http1::Builder::new()
                                .preserve_header_case(true)
                                .title_case_headers(true)
                                .serve_connection(TokioIo::new(stream), svc)
                                .with_upgrades()
                                .await;
                        });
                    }
                }
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(tx) = self.shutdown.lock().take() {
            let _ = tx.send(());
        }
    }

    // ------------------------------------------------------------ flow bookkeeping

    fn emit(&self, s: FlowSummary) {
        let _ = self.events.send(Event::Upsert(s));
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Flow)) {
        if let Some(s) = self.store.update(id, |fl| {
            f(fl);
            fl.summary.clone()
        }) {
            self.emit(s);
        }
    }

    fn begin(&self, rq: &ReqData, kind: &'static str, force: bool) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if force || self.recording.load(Ordering::Relaxed) {
            let (host, path) = split_url(&rq.url);
            let (body, note) = clamp_body(&rq.body);
            let summary = FlowSummary {
                id,
                kind,
                method: rq.method.to_string(),
                url: rq.url.clone(),
                host,
                path,
                status: None,
                state: "pending",
                paused: None,
                content_type: None,
                req_size: rq.body.len() as u64,
                res_size: 0,
                started_at: now_ms(),
                duration_ms: None,
                error: None,
                mocked: false,
            };
            self.emit(summary.clone());
            self.store.insert(Flow {
                summary,
                request: Message { headers: to_pairs(&rq.headers), body, note },
                response: None,
            });
        }
        id
    }

    fn set_request(&self, id: u64, rq: &ReqData) {
        let (host, path) = split_url(&rq.url);
        let (body, note) = clamp_body(&rq.body);
        self.update(id, |f| {
            f.summary.method = rq.method.to_string();
            f.summary.url = rq.url.clone();
            f.summary.host = host;
            f.summary.path = path;
            f.summary.req_size = rq.body.len() as u64;
            f.request = Message { headers: to_pairs(&rq.headers), body, note };
        });
    }

    fn set_response(&self, id: u64, status: StatusCode, headers: &HeaderMap, body: &Bytes, note: Option<String>) {
        let (stored, n2) = clamp_body(body);
        self.update(id, |f| {
            f.summary.status = Some(status.as_u16());
            f.summary.content_type = headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
            f.summary.res_size = body.len() as u64;
            f.response = Some(Message { headers: to_pairs(headers), body: stored, note: note.or(n2) });
        });
    }

    fn finish(&self, id: u64, start: Instant, mocked: bool) {
        self.update(id, |f| {
            f.summary.state = "done";
            f.summary.mocked = mocked;
            f.summary.duration_ms = Some(start.elapsed().as_millis() as u64);
        });
    }

    fn fail(&self, id: u64, msg: &str, start: Instant) {
        self.update(id, |f| {
            f.summary.state = "error";
            f.summary.error = Some(msg.to_string());
            f.summary.duration_ms = Some(start.elapsed().as_millis() as u64);
        });
    }

    pub fn clear(&self) {
        self.resume_all();
        self.store.clear();
        let _ = self.events.send(Event::Cleared);
    }

    // ------------------------------------------------------------ breakpoints

    async fn pause(&self, id: u64, phase: &'static str) -> BpAction {
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);
        self.update(id, |f| {
            f.summary.state = "paused";
            f.summary.paused = Some(phase);
        });
        let action = rx.await.unwrap_or(BpAction::Continue(None));
        self.update(id, |f| {
            if f.summary.state == "paused" {
                f.summary.state = "pending";
            }
            f.summary.paused = None;
        });
        action
    }

    pub fn resume(&self, id: u64, action: BpAction) -> bool {
        match self.pending.lock().remove(&id) {
            Some(tx) => tx.send(action).is_ok(),
            None => false,
        }
    }

    pub fn resume_all(&self) {
        for (_, tx) in self.pending.lock().drain() {
            let _ = tx.send(BpAction::Continue(None));
        }
    }

    fn breakpoint_hit(&self, rq: &ReqData, on_request: bool) -> bool {
        let m = rq.method.as_str();
        self.rules.read().iter().any(|r| {
            r.kind == RuleKind::Breakpoint
                && (if on_request { r.on_request } else { r.on_response })
                && r.matches(m, &rq.url)
        })
    }

    // ------------------------------------------------------------ the pipeline

    async fn pipeline(self: &Arc<Self>, id: u64, mut rq: ReqData, upgrade: Option<OnUpgrade>) -> Response<ResBody> {
        let start = Instant::now();
        let is_head = rq.method == Method::HEAD;

        // 1. Mock (map local)
        let mock = {
            let m = rq.method.as_str();
            self.rules.read().iter().find(|r| r.kind == RuleKind::Mock && r.matches(m, &rq.url)).cloned()
        };
        if let Some(rule) = mock {
            let (status, headers, body) = build_mock(&rule, &rq);
            self.set_response(id, status, &headers, &body, None);
            self.finish(id, start, true);
            return respond(status, headers, body, is_head);
        }

        let recording = self.recording.load(Ordering::Relaxed);

        // 2. Request breakpoint
        if recording && self.breakpoint_hit(&rq, true) {
            match self.pause(id, "request").await {
                BpAction::Abort => {
                    self.fail(id, &crate::tr!("Aborted at breakpoint", "Đã huỷ tại breakpoint"), start);
                    return text_response(StatusCode::SERVICE_UNAVAILABLE, "Peek: request aborted at breakpoint");
                }
                BpAction::Continue(Some(ed)) => {
                    apply_request_edit(&mut rq, ed);
                    self.set_request(id, &rq);
                }
                BpAction::Continue(None) => {}
            }
        }

        // 3. Forward upstream
        let upstream = match build_upstream(&rq, upgrade.is_some()) {
            Ok(r) => r,
            Err(e) => {
                self.fail(id, &e.to_string(), start);
                return text_response(StatusCode::BAD_REQUEST, &format!("Peek: {e}"));
            }
        };
        let resp = match tokio::time::timeout(Duration::from_secs(120), self.client.request(upstream)).await {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => {
                let msg = err_chain(&e);
                self.fail(id, &msg, start);
                return text_response(StatusCode::BAD_GATEWAY, &format!("Peek: {msg}"));
            }
            Err(_) => {
                self.fail(id, &crate::tr!("Timed out (120s)", "Hết thời gian chờ (120s)"), start);
                return text_response(StatusCode::GATEWAY_TIMEOUT, "Peek: upstream timeout");
            }
        };

        // 3a. WebSocket / protocol upgrade: splice both sides together.
        if let Some(client_up) = upgrade {
            if resp.status() == StatusCode::SWITCHING_PROTOCOLS {
                let mut resp = resp;
                let server_up = hyper::upgrade::on(&mut resp);
                tokio::spawn(async move {
                    if let (Ok(a), Ok(b)) = tokio::join!(client_up, server_up) {
                        let _ = tokio::io::copy_bidirectional(&mut TokioIo::new(a), &mut TokioIo::new(b)).await;
                    }
                });
                let (parts, _) = resp.into_parts();
                self.set_response(id, parts.status, &parts.headers, &Bytes::new(), Some(crate::tr!("WebSocket — frames are not recorded", "WebSocket — nội dung frame không được ghi")));
                self.finish(id, start, false);
                let mut out = Response::new(full(Bytes::new()));
                *out.status_mut() = parts.status;
                *out.headers_mut() = parts.headers;
                return out;
            }
        }

        let (parts, body) = resp.into_parts();

        // 3b. Streams (SSE, media, huge files) are passed through without buffering.
        if should_stream(&parts.headers) {
            self.set_response(id, parts.status, &parts.headers, &Bytes::new(), Some(crate::tr!("Streaming — body passed through, not stored", "Streaming — body được chuyển thẳng, không lưu")));
            self.finish(id, start, false);
            let mut headers = parts.headers;
            strip_hop_by_hop(&mut headers);
            let mut out = Response::new(body.boxed());
            *out.status_mut() = parts.status;
            *out.headers_mut() = headers;
            return out;
        }

        let body = match body.collect().await {
            Ok(b) => b.to_bytes(),
            Err(e) => {
                let msg = err_chain(&e);
                self.fail(id, &msg, start);
                return text_response(StatusCode::BAD_GATEWAY, &format!("Peek: {msg}"));
            }
        };
        let (mut status, mut headers, mut body) = (parts.status, parts.headers, body);

        // 4. Response breakpoint (body is decompressed so it can be edited as text)
        if recording && self.breakpoint_hit(&rq, false) {
            if headers.contains_key(header::CONTENT_ENCODING) {
                let (dec, err) = decode_body(&to_pairs(&headers), &body);
                if err.is_none() {
                    body = dec;
                    headers.remove(header::CONTENT_ENCODING);
                }
            }
            self.set_response(id, status, &headers, &body, None);
            match self.pause(id, "response").await {
                BpAction::Abort => {
                    self.fail(id, &crate::tr!("Aborted at breakpoint", "Đã huỷ tại breakpoint"), start);
                    return text_response(StatusCode::SERVICE_UNAVAILABLE, "Peek: response aborted at breakpoint");
                }
                BpAction::Continue(Some(ed)) => {
                    if let Some(s) = ed.status.and_then(|s| StatusCode::from_u16(s).ok()) {
                        status = s;
                    }
                    headers = pairs_to_headers(&ed.headers);
                    if let Some(b) = ed.body {
                        body = Bytes::from(b);
                        headers.remove(header::CONTENT_ENCODING);
                    }
                }
                BpAction::Continue(None) => {}
            }
        }

        self.set_response(id, status, &headers, &body, None);
        self.finish(id, start, false);
        respond(status, headers, body, is_head)
    }

    /// Re-send a captured request (optionally edited). Returns the new flow id.
    pub fn repeat(self: &Arc<Self>, id: u64, edit: Option<EditedMessage>) -> Result<u64> {
        let (kind, method, url, headers, body) = self
            .store
            .with(id, |f| (f.summary.kind, f.summary.method.clone(), f.summary.url.clone(), f.request.headers.clone(), f.request.body.clone()))
            .ok_or_else(|| anyhow!(crate::tr!("Request not found", "Không tìm thấy request")))?;
        if kind == "tunnel" {
            return Err(anyhow!(crate::tr!("Cannot resend a tunnel (HTTPS not decrypted)", "Không thể gửi lại kết nối tunnel (HTTPS chưa giải mã)")));
        }
        let mut rq = ReqData {
            method: Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET),
            url,
            headers: pairs_to_headers(&headers),
            body,
        };
        if let Some(ed) = edit {
            apply_request_edit(&mut rq, ed);
        }
        let new_id = self.begin(&rq, "http", true);
        let st = self.clone();
        tokio::spawn(async move {
            let _ = st.pipeline(new_id, rq, None).await;
        });
        Ok(new_id)
    }

    // ------------------------------------------------------------ CONNECT / HTTPS

    fn should_decrypt(&self, host: &str) -> bool {
        self.ssl_enabled.load(Ordering::Relaxed)
            && !self.failed_hosts.lock().contains(host)
            && !self.bypass.read().iter().any(|p| glob(p.trim(), host))
    }

    pub fn retry_host(&self, host: &str) {
        self.failed_hosts.lock().remove(host);
    }

    pub fn forget_failed_hosts(&self) {
        self.failed_hosts.lock().clear();
    }

    fn handle_connect(self: &Arc<Self>, req: Request<Incoming>) -> Response<ResBody> {
        let Some(authority) = req.uri().authority().map(|a| a.to_string()) else {
            return text_response(StatusCode::BAD_REQUEST, "Peek: bad CONNECT target");
        };
        let host = req.uri().host().unwrap_or_default().to_string();
        let port = req.uri().port_u16().unwrap_or(443);
        let decrypt = self.should_decrypt(&host);
        let st = self.clone();
        tokio::spawn(async move {
            let Ok(upgraded) = hyper::upgrade::on(req).await else { return };
            let io = TokioIo::new(upgraded);
            if port == 80 {
                // Plain HTTP inside a tunnel: still readable without TLS.
                let origin = Origin { scheme: "http", authority: authority.into() };
                st.serve_inner(io, origin).await;
            } else if decrypt {
                st.serve_mitm(io, host, authority).await;
            } else {
                st.tunnel(io, authority, None).await;
            }
        });
        Response::new(full(Bytes::new()))
    }

    async fn serve_inner<S>(self: &Arc<Self>, io: S, origin: Origin)
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    {
        let st = self.clone();
        let svc = service_fn(move |req| handle(st.clone(), req, Some(origin.clone())));
        let _ = http1::Builder::new()
            .title_case_headers(true)
            .serve_connection(TokioIo::new(io), svc)
            .with_upgrades()
            .await;
    }

    async fn serve_mitm(self: &Arc<Self>, io: TokioIo<hyper::upgrade::Upgraded>, host: String, authority: String) {
        // Read the ClientHello first: it tells us the real hostname (SNI) and lets us tell a
        // browser's unused pre-connect (closes before ClientHello) from a real rejection.
        let start = match LazyConfigAcceptor::new(rustls::server::Acceptor::default(), io).await {
            Ok(s) => s,
            Err(_) => return, // closed before ClientHello: pre-connect / not TLS — nothing to show
        };
        let sni = start.client_hello().server_name().map(|s| s.to_string());
        let cert_host = sni.clone().unwrap_or_else(|| host.clone());
        let port = authority.rsplit_once(':').map(|(_, p)| p).unwrap_or("443");
        let authority = format!("{cert_host}:{port}");

        let cfg = match self.ca.server_config(&cert_host) {
            Ok(c) => c,
            Err(e) => return self.tls_failed(&host, &cert_host, &crate::tr!("cannot create certificate: {e}", "không tạo được chứng chỉ: {e}")),
        };
        match start.into_stream(cfg).await {
            Ok(tls) => {
                let origin = Origin { scheme: "https", authority: authority.into() };
                self.serve_inner(tls, origin).await;
            }
            Err(e) => self.tls_failed(&host, &cert_host, &e.to_string()),
        }
    }

    /// The client sent a ClientHello and then refused our certificate (alert or hang-up).
    fn tls_failed(&self, connect_host: &str, cert_host: &str, reason: &str) {
        eprintln!("peek: TLS rejected for {cert_host}: {reason}");
        {
            let mut f = self.failed_hosts.lock();
            f.insert(connect_host.to_string());
            f.insert(cert_host.to_string());
        }
        let rq = ReqData {
            method: Method::CONNECT,
            url: format!("https://{cert_host}"),
            headers: HeaderMap::new(),
            body: Bytes::new(),
        };
        let id = self.begin(&rq, "tunnel", false);
        self.fail(
            id,
            &crate::tr!(
                "The device/app rejected Peek's certificate ({reason}). \
                 Make sure the CA is installed AND trusted on the device (iOS: General → About → Certificate Trust Settings). \
                 Apps using SSL pinning cannot be decrypted. This host now passes through — click \"Retry decrypting\" after installing.",
                "Thiết bị/ứng dụng không chấp nhận chứng chỉ của Peek ({reason}). \
                 Kiểm tra đã cài VÀ bật tin cậy CA trên thiết bị (iOS: Cài đặt chung → Giới thiệu → Cài đặt tin cậy chứng nhận). \
                 Nếu app dùng SSL pinning thì không giải mã được. Từ giờ host này đi thẳng — bấm \"Thử giải mã lại\" sau khi cài xong."
            ),
            Instant::now(),
        );
    }

    async fn tunnel(&self, io: TokioIo<hyper::upgrade::Upgraded>, authority: String, note: Option<String>) {
        let start = Instant::now();
        let rq = ReqData {
            method: Method::CONNECT,
            url: format!("https://{}", authority.trim_end_matches(":443")),
            headers: HeaderMap::new(),
            body: Bytes::new(),
        };
        let id = self.begin(&rq, "tunnel", false);
        if let Some(n) = note {
            self.update(id, |f| f.summary.error = Some(n));
        }
        let conn = tokio::time::timeout(Duration::from_secs(15), TcpStream::connect(&authority)).await;
        match conn {
            Ok(Ok(mut server)) => {
                let _ = server.set_nodelay(true);
                let mut client = io;
                let (up, down) = tokio::io::copy_bidirectional(&mut client, &mut server).await.unwrap_or((0, 0));
                self.update(id, |f| {
                    f.summary.req_size = up;
                    f.summary.res_size = down;
                });
                self.finish(id, start, false);
            }
            Ok(Err(e)) => self.fail(id, &e.to_string(), start),
            Err(_) => self.fail(id, &crate::tr!("Connection timed out", "Kết nối quá thời gian"), start),
        }
    }

    fn is_self(&self, uri: &Uri) -> bool {
        let Some(host) = uri.host() else { return false };
        if host.eq_ignore_ascii_case("peek.ssl") {
            return true;
        }
        let port = uri.port_u16().unwrap_or(80);
        if port != self.port.load(Ordering::Relaxed) {
            return false;
        }
        matches!(host, "localhost" | "127.0.0.1" | "0.0.0.0" | "[::1]")
            || local_ip_address::local_ip().map(|ip| ip.to_string() == host).unwrap_or(false)
    }
}

// ---------------------------------------------------------------- service entry

async fn handle(state: Arc<ProxyState>, mut req: Request<Incoming>, origin: Option<Origin>) -> Result<Response<ResBody>, Infallible> {
    if req.method() == Method::CONNECT {
        return Ok(state.handle_connect(req));
    }
    let url = match &origin {
        Some(o) => {
            let auth = display_authority(o.scheme, &o.authority);
            if auth.split(':').next() == Some("peek.ssl") {
                return Ok(local_page(&state, req.uri().path(), wants_vi(req.headers())));
            }
            let pq = req.uri().path_and_query().map(|p| p.as_str()).unwrap_or("/");
            format!("{}://{}{}", o.scheme, auth, pq)
        }
        None => {
            // Origin-form request straight to the proxy port, or to peek.ssl → setup page.
            if req.uri().authority().is_none() || state.is_self(req.uri()) {
                return Ok(local_page(&state, req.uri().path(), wants_vi(req.headers())));
            }
            req.uri().to_string()
        }
    };

    let upgrade = is_upgrade(req.headers()).then(|| hyper::upgrade::on(&mut req));
    let (parts, body) = req.into_parts();
    let body = match body.collect().await {
        Ok(c) => c.to_bytes(),
        Err(e) => return Ok(text_response(StatusCode::BAD_REQUEST, &format!("Peek: {e}"))),
    };
    let rq = ReqData { method: parts.method, url, headers: parts.headers, body };
    let id = state.begin(&rq, if upgrade.is_some() { "ws" } else { "http" }, false);
    Ok(state.pipeline(id, rq, upgrade).await)
}

// ---------------------------------------------------------------- helpers

fn full(b: Bytes) -> ResBody {
    Full::new(b).map_err(|never| match never {}).boxed()
}

fn text_response(status: StatusCode, msg: &str) -> Response<ResBody> {
    let mut r = Response::new(full(Bytes::from(msg.to_string())));
    *r.status_mut() = status;
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    r
}

fn respond(status: StatusCode, mut headers: HeaderMap, body: Bytes, is_head: bool) -> Response<ResBody> {
    strip_hop_by_hop(&mut headers);
    let no_body = is_head || status == StatusCode::NO_CONTENT || status == StatusCode::NOT_MODIFIED;
    if !no_body {
        headers.insert(header::CONTENT_LENGTH, HeaderValue::from(body.len()));
    }
    let mut r = Response::new(full(if no_body { Bytes::new() } else { body }));
    *r.status_mut() = status;
    *r.headers_mut() = headers;
    r
}

const HOP_BY_HOP: [&str; 9] = [
    "connection",
    "keep-alive",
    "proxy-connection",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn strip_hop_by_hop(h: &mut HeaderMap) {
    for name in HOP_BY_HOP {
        h.remove(name);
    }
}

fn is_upgrade(h: &HeaderMap) -> bool {
    h.contains_key(header::UPGRADE)
        && h.get(header::CONNECTION)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.to_ascii_lowercase().contains("upgrade"))
}

fn should_stream(h: &HeaderMap) -> bool {
    let ct = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_ascii_lowercase();
    let len = h
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    ct.contains("text/event-stream")
        || ct.starts_with("video/")
        || ct.starts_with("audio/")
        || len.is_some_and(|l| l > 64 * 1024 * 1024)
}

fn build_upstream(rq: &ReqData, keep_upgrade: bool) -> Result<Request<Full<Bytes>>> {
    let uri: Uri = rq.url.parse().context(crate::tr!("Invalid URL", "URL không hợp lệ"))?;
    let scheme = uri.scheme_str().unwrap_or("http").to_string();
    let authority = uri.authority().ok_or_else(|| anyhow!(crate::tr!("URL has no host", "URL thiếu host")))?.to_string();
    let mut req = Request::new(Full::new(rq.body.clone()));
    *req.method_mut() = rq.method.clone();
    *req.uri_mut() = uri;
    *req.version_mut() = Version::HTTP_11;
    let h = req.headers_mut();
    for (k, v) in rq.headers.iter() {
        let n = k.as_str();
        let hop = HOP_BY_HOP.contains(&n) && !(keep_upgrade && (n == "connection" || n == "upgrade"));
        if hop || k == header::HOST || k == header::CONTENT_LENGTH {
            continue;
        }
        h.append(k.clone(), v.clone());
    }
    h.insert(header::HOST, HeaderValue::from_str(&display_authority(&scheme, &authority))?);
    if !rq.body.is_empty() || matches!(rq.method, Method::POST | Method::PUT | Method::PATCH) {
        h.insert(header::CONTENT_LENGTH, HeaderValue::from(rq.body.len()));
    }
    Ok(req)
}

fn apply_request_edit(rq: &mut ReqData, ed: EditedMessage) {
    if let Some(m) = ed.method.and_then(|m| Method::from_bytes(m.trim().to_ascii_uppercase().as_bytes()).ok()) {
        rq.method = m;
    }
    if let Some(u) = ed.url {
        let u = u.trim();
        if u.parse::<Uri>().ok().is_some_and(|x| x.authority().is_some()) {
            rq.url = u.to_string();
        }
    }
    rq.headers = pairs_to_headers(&ed.headers);
    if let Some(b) = ed.body {
        rq.body = Bytes::from(b);
        rq.headers.remove(header::CONTENT_ENCODING);
    }
}

fn build_mock(rule: &Rule, rq: &ReqData) -> (StatusCode, HeaderMap, Bytes) {
    let mut h = HeaderMap::new();
    // Make mocks usable from browsers: answer CORS automatically.
    if let Some(origin) = rq.headers.get(header::ORIGIN) {
        h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
        h.insert(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, HeaderValue::from_static("true"));
        if rq.method == Method::OPTIONS && rq.headers.contains_key(header::ACCESS_CONTROL_REQUEST_METHOD) {
            let m = rq.headers.get(header::ACCESS_CONTROL_REQUEST_METHOD).cloned().unwrap_or(HeaderValue::from_static("*"));
            h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, m);
            let hdrs = rq.headers.get(header::ACCESS_CONTROL_REQUEST_HEADERS).cloned().unwrap_or(HeaderValue::from_static("*"));
            h.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, hdrs);
            h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("600"));
            return (StatusCode::NO_CONTENT, h, Bytes::new());
        }
    }
    if let Ok(v) = HeaderValue::from_str(rule.content_type.trim()) {
        if !rule.content_type.trim().is_empty() {
            h.insert(header::CONTENT_TYPE, v);
        }
    }
    for (k, v) in parse_header_lines(&rule.headers) {
        if let (Ok(k), Ok(v)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(&v)) {
            h.insert(k, v);
        }
    }
    h.insert("x-peek-mock", HeaderValue::from_static("1"));
    let file = rule.file.trim();
    let body = if file.is_empty() {
        Bytes::from(rule.body.clone())
    } else {
        match std::fs::read(file) {
            Ok(b) => Bytes::from(b),
            Err(e) => {
                h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
                return (StatusCode::INTERNAL_SERVER_ERROR, h, Bytes::from(crate::tr!("Peek: cannot read file {file}: {e}", "Peek: không đọc được file {file}: {e}")));
            }
        }
    };
    (StatusCode::from_u16(rule.status).unwrap_or(StatusCode::OK), h, body)
}

fn local_page(state: &ProxyState, path: &str, vi: bool) -> Response<ResBody> {
    if path.starts_with("/cert") || path.starts_with("/ca") || path.starts_with("/ssl") {
        let mut r = Response::new(full(Bytes::from(state.ca.cert_pem.clone())));
        let h = r.headers_mut();
        h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-x509-ca-cert"));
        h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"peek-ca.pem\""));
        return r;
    }
    let head = r#"<!doctype html><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1">
<title>Peek</title><style>body{font:16px/1.5 -apple-system,system-ui,sans-serif;max-width:560px;margin:40px auto;padding:0 20px;color:#1c1c1e}
a.b{display:inline-block;background:#0a84ff;color:#fff;padding:12px 20px;border-radius:10px;text-decoration:none;font-weight:600}
li{margin:6px 0}</style>"#;
    let body = if vi {
        r#"<h1>Peek đang hoạt động ✓</h1><p>Thiết bị này đang đi qua proxy Peek.</p>
<p><a class=b href="/cert.pem">Tải chứng chỉ Peek</a></p>
<h3>iPhone / iPad</h3><ol><li>Tải chứng chỉ ở trên → Cho phép</li><li>Cài đặt → Đã tải về hồ sơ → Cài đặt</li>
<li>Cài đặt → Cài đặt chung → Giới thiệu → Cài đặt tin cậy chứng nhận → bật <b>Peek Root CA</b></li></ol>
<h3>Android</h3><ol><li>Tải chứng chỉ ở trên</li><li>Cài đặt → Bảo mật → Mã hoá &amp; thông tin xác thực → Cài chứng chỉ → Chứng chỉ CA</li>
<li>Lưu ý: app Android 7+ chỉ tin CA người dùng nếu app cho phép (network_security_config)</li></ol>"#
    } else {
        r#"<h1>Peek is working ✓</h1><p>This device is going through the Peek proxy.</p>
<p><a class=b href="/cert.pem">Download Peek certificate</a></p>
<h3>iPhone / iPad</h3><ol><li>Download the certificate above → Allow</li><li>Settings → Profile Downloaded → Install</li>
<li>Settings → General → About → Certificate Trust Settings → enable <b>Peek Root CA</b></li></ol>
<h3>Android</h3><ol><li>Download the certificate above</li><li>Settings → Security → Encryption &amp; credentials → Install a certificate → CA certificate</li>
<li>Note: on Android 7+, apps only trust user CAs if the app allows it (network_security_config)</li></ol>"#
    };
    let html = format!("{head}{body}");
    let mut r = Response::new(full(Bytes::from(html)));
    r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    r
}

fn wants_vi(h: &HeaderMap) -> bool {
    h.get(header::ACCEPT_LANGUAGE).and_then(|v| v.to_str().ok()).is_some_and(|v| v.trim_start().to_ascii_lowercase().starts_with("vi"))
}

fn display_authority(scheme: &str, authority: &str) -> String {
    match (scheme, authority.rsplit_once(':')) {
        ("https", Some((h, "443"))) | ("http", Some((h, "80"))) => h.to_string(),
        _ => authority.to_string(),
    }
}

fn split_url(url: &str) -> (String, String) {
    match url.parse::<Uri>() {
        Ok(u) => (
            u.authority().map(|a| a.to_string()).unwrap_or_default(),
            u.path_and_query().map(|p| p.to_string()).unwrap_or_default(),
        ),
        Err(_) => (String::new(), url.to_string()),
    }
}

pub fn to_pairs(h: &HeaderMap) -> Vec<(String, String)> {
    h.iter()
        .map(|(k, v)| (k.as_str().to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned()))
        .collect()
}

fn pairs_to_headers(pairs: &[(String, String)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (k, v) in pairs {
        if let (Ok(k), Ok(v)) = (HeaderName::from_bytes(k.trim().as_bytes()), HeaderValue::from_str(v.trim())) {
            h.append(k, v);
        }
    }
    h
}

fn err_chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        let m = c.to_string();
        if !s.contains(&m) {
            s.push_str(": ");
            s.push_str(&m);
        }
        cur = c.source();
    }
    s
}
