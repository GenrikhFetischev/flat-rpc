use flat_rpc_client::Connection;
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::{
    client::IntoClientRequest,
    http::{HeaderMap, HeaderName, HeaderValue},
};
use tokio_tungstenite::{
    connect_async_tls_with_config,
    tungstenite::{protocol::WebSocketConfig, Message},
};

/// Connect over ws or wss on Tokio. Use wss for credentials.
///
/// With the facade's `client` and `websocket` features enabled,
/// run against a local WebSocket server on port 8080.
///
/// ```no_run
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), flat_rpc_websocket::ConnectError> {
/// let handle = flat_rpc_websocket::Client::new()
///     .header("X-Client", "notes")?
///     .connect("ws://127.0.0.1:8080/").await?;
/// handle.close().await;
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
pub struct Client {
    headers: HeaderMap,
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
        tokio::spawn(driver);
        Ok(handle)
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
        let config = WebSocketConfig::default()
            .max_message_size(Some(1 << 20))
            .max_frame_size(Some(1 << 20));
        let mut roots = self.roots.unwrap_or_else(rustls::RootCertStore::empty);
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let tls = rustls::ClientConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| ConnectError)?
        .with_root_certificates(roots)
        .with_no_client_auth();
        let connector = tokio_tungstenite::Connector::Rustls(tls.into());
        let (socket, _) =
            connect_async_tls_with_config(request, Some(config), false, Some(connector))
                .await
                .map_err(|_| ConnectError)?;
        let (handle, mut driver) = Connection::builder().build().map_err(|_| ConnectError)?;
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
