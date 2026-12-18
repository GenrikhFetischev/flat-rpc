use flat_rpc_client::Connection;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest,
    http::{HeaderMap, HeaderName, HeaderValue},
};
use tokio_tungstenite::{
    tungstenite::{protocol::WebSocketConfig, Message},
    WebSocketStream,
};

/// Connect over ws or wss on Tokio. Use wss for credentials.
///
#[derive(Default)]
pub struct Client {
    headers: HeaderMap,
    caller: Option<flat_rpc_client::Builder>,
    roots: Option<rustls::RootCertStore>,
}

#[derive(Debug)]
pub struct ConnectError;

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebSocket configuration or connection failed")
    }
}
impl std::error::Error for ConnectError {}

impl Client {
    pub fn new() -> Self {
        Self::default()
    }
    /// Configure caller limits, deadlines and interceptors before connecting.
    pub fn caller(mut self, builder: flat_rpc_client::Builder) -> Self {
        self.caller = Some(builder);
        self
    }

    /// Add an application header without overriding WebSocket negotiation.
    pub fn header(mut self, name: &str, value: &str) -> Result<Self, ConnectError> {
        let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| ConnectError)?;
        if name.as_str().starts_with("sec-websocket-")
            || matches!(
                name.as_str(),
                "host"
                    | "upgrade"
                    | "connection"
                    | "content-length"
                    | "transfer-encoding"
                    | "te"
                    | "trailer"
                    | "proxy-connection"
                    | "keep-alive"
                    | "expect"
            )
        {
            return Err(ConnectError);
        }
        let mut value = HeaderValue::from_str(value).map_err(|_| ConnectError)?;
        value.set_sensitive(true);
        self.headers.insert(name, value);
        Ok(self)
    }
    /// Trust a DER certificate in addition to the public WebPKI roots.
    pub fn add_root(mut self, der: &[u8]) -> Result<Self, ConnectError> {
        self.roots
            .get_or_insert_with(rustls::RootCertStore::empty)
            .add(der.into())
            .map_err(|_| ConnectError)?;
        Ok(self)
    }

    /// Start one background task on the current Tokio runtime.
    pub async fn connect(self, url: &str) -> Result<Connection, ConnectError> {
        let (handle, driver) = self.connect_with_driver(url).await?;
        let task = tokio::spawn(driver);
        Ok(handle.with_shutdown(async move {
            let _ = task.await;
        }))
    }
    /// Poll the returned future alongside calls. Dropping it disconnects all handles.
    pub async fn connect_with_driver(
        self,
        url: &str,
    ) -> Result<
        (
            Connection,
            impl std::future::Future<Output = ()> + Send + 'static,
        ),
        ConnectError,
    > {
        let mut request = url.into_client_request().map_err(|_| ConnectError)?;
        if !matches!(request.uri().scheme_str(), Some("ws" | "wss"))
            || request
                .uri()
                .authority()
                .is_some_and(|a| a.as_str().contains('@'))
        {
            return Err(ConnectError);
        }
        request.headers_mut().extend(self.headers);
        let (handle, mut driver) = self
            .caller
            .unwrap_or_else(Connection::builder)
            .build()
            .map_err(|_| ConnectError)?;
        let config = WebSocketConfig::default()
            .max_message_size(Some(driver.max_frame_size()))
            .max_frame_size(Some(driver.max_frame_size()));
        let mut roots = self.roots.unwrap_or_else(rustls::RootCertStore::empty);
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = rustls::ClientConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| ConnectError)?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let uri = request.uri();
        let host = uri.host().ok_or(ConnectError)?.trim_matches(['[', ']']);
        let secure = uri.scheme_str() == Some("wss");
        let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
        let tcp = tokio::net::TcpStream::connect((host, port))
            .await
            .map_err(|_| ConnectError)?;
        let stream = if secure {
            let name = rustls::pki_types::ServerName::try_from(host.to_owned())
                .map_err(|_| ConnectError)?;
            let tls = tokio_rustls::TlsConnector::from(std::sync::Arc::new(tls))
                .connect(name, tcp)
                .await
                .map_err(|_| ConnectError)?;
            upgrade(request, tls).await?
        } else {
            upgrade(request, tcp).await?
        };
        let socket = WebSocketStream::from_raw_socket(
            stream,
            tokio_tungstenite::tungstenite::protocol::Role::Client,
            Some(config),
        )
        .await;

        let task = async move {
            let (mut writer, mut reader) = socket.split();
            let (mut outbound, mut inbound) = driver.split();
            let read = async {
                while let Some(Ok(message)) = reader.next().await {
                    match message {
                        Message::Binary(bytes) => {
                            if inbound.receive(&bytes).is_err() {
                                break;
                            }
                        }
                        Message::Ping(_) | Message::Pong(_) => continue,
                        _ => break,
                    }
                }
            };
            let write = async {
                while let Some(frame) = outbound.next().await {
                    let message = Message::Binary(frame.bytes().to_vec().into());
                    tokio::select! {
                        biased;
                        _ = frame.closed() => return,
                        result = writer.send(message) => if result.is_err() { return; }
                    }
                    frame.sent();
                }
            };
            tokio::select! {
                _ = read => {},
                _ = write => {},
            }
            drop(driver);
            let _ = tokio::time::timeout(Duration::from_secs(1), writer.close()).await;
        };
        Ok((handle, task))
    }
}

// Tungstenite 0.30 traces the raw HTTP request, including credentials. Keep
// its framing implementation but let Hyper perform the bounded HTTP upgrade.
async fn upgrade(
    mut request: hyper::Request<()>,
    stream: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + 'static,
) -> Result<hyper_util::rt::TokioIo<hyper::upgrade::Upgraded>, ConnectError> {
    use hyper::header::*;
    use hyper_util::rt::TokioIo;
    let expected = tokio_tungstenite::tungstenite::handshake::derive_accept_key(
        request.headers()[SEC_WEBSOCKET_KEY].as_bytes(),
    );
    *request.uri_mut() = request
        .uri()
        .path_and_query()
        .cloned()
        .ok_or(ConnectError)?
        .into();
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|_| ConnectError)?;
    let response = async move {
        let response = sender
            .send_request(request.map(|_| http_body_util::Empty::<hyper::body::Bytes>::new()))
            .await
            .map_err(|_| ConnectError)?;
        let headers = response.headers();
        if response.status() != hyper::StatusCode::SWITCHING_PROTOCOLS
            || response.version() != hyper::Version::HTTP_11
            || headers.get_all(SEC_WEBSOCKET_ACCEPT).iter().count() != 1
            || headers
                .get(SEC_WEBSOCKET_ACCEPT)
                .is_none_or(|v| v != expected.as_str())
            || headers.get_all(UPGRADE).iter().count() != 1
            || headers
                .get(UPGRADE)
                .is_none_or(|v| !v.as_bytes().eq_ignore_ascii_case(b"websocket"))
            || !headers
                .get_all(CONNECTION)
                .iter()
                .filter_map(|v| v.to_str().ok())
                .flat_map(|v| v.split(','))
                .any(|v| v.trim().eq_ignore_ascii_case("upgrade"))
            || headers.contains_key(SEC_WEBSOCKET_PROTOCOL)
            || headers.contains_key(SEC_WEBSOCKET_EXTENSIONS)
        {
            return Err(ConnectError);
        }
        hyper::upgrade::on(response)
            .await
            .map(TokioIo::new)
            .map_err(|_| ConnectError)
    };
    let (_, stream) = tokio::try_join!(
        async { connection.with_upgrades().await.map_err(|_| ConnectError) },
        response
    )?;
    Ok(stream)
}
