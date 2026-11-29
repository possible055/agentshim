use std::{
    collections::HashMap,
    io,
    pin::Pin,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context, Poll},
    time::{Duration, Instant, SystemTime},
};

use rmcp::{
    RoleServer,
    model::{
        ClientNotification, ClientRequest, ErrorCode, JsonRpcMessage, ProtocolVersion, RequestId,
        ServerResult,
    },
    service::{RxJsonRpcMessage, TxJsonRpcMessage},
    transport::{IntoTransport, Transport},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_util::sync::CancellationToken;

pub(super) const MAX_RECEIVE_FRAME_BYTES: usize = 8 * 1024 * 1024;
const MAX_PENDING_MCP_REQUESTS: usize = 256;
const MAX_PENDING_MCP_REQUEST_BYTES: usize = 16 * 1024 * 1024;
const MCP_WRITE_STALL_TIMEOUT: Duration = Duration::from_secs(5);
const MCP_WRITE_STALL_POLL: Duration = Duration::from_millis(100);

pub(super) struct ReceiveFrameReader<R> {
    inner: R,
    frame_bytes: usize,
    failed: bool,
}

impl<R> ReceiveFrameReader<R> {
    pub(super) fn new(inner: R) -> Self {
        Self {
            inner,
            frame_bytes: 0,
            failed: false,
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for ReceiveFrameReader<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.failed {
            return Poll::Ready(Err(frame_too_large()));
        }

        let before = buffer.filled().len();
        let result = Pin::new(&mut self.inner).poll_read(context, buffer);
        if let Poll::Ready(Ok(())) = result {
            let mut frame_bytes = self.frame_bytes;
            for byte in &buffer.filled()[before..] {
                if *byte == b'\n' {
                    frame_bytes = 0;
                } else {
                    frame_bytes += 1;
                    if frame_bytes > MAX_RECEIVE_FRAME_BYTES {
                        tracing::warn!(
                            target: "agentshim",
                            event = "mcp_frame_rejected",
                            phase = "transport",
                            outcome = "rejected",
                            error_class = "validation",
                            reason = "frame_too_large",
                            frame_limit_bytes = MAX_RECEIVE_FRAME_BYTES
                        );
                        buffer.set_filled(before);
                        self.failed = true;
                        return Poll::Ready(Err(frame_too_large()));
                    }
                }
            }
            self.frame_bytes = frame_bytes;
        }
        result
    }
}

fn frame_too_large() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("encoded JSON-RPC frame exceeds {MAX_RECEIVE_FRAME_BYTES} bytes before delimiter"),
    )
}

pub(super) struct ProgressWriter<W> {
    inner: W,
    last_progress: Arc<AtomicU64>,
}

impl<W> ProgressWriter<W> {
    pub(super) fn new(inner: W) -> (Self, Arc<AtomicU64>) {
        let last_progress = Arc::new(AtomicU64::new(monotonic_millis()));
        (
            Self {
                inner,
                last_progress: Arc::clone(&last_progress),
            },
            last_progress,
        )
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for ProgressWriter<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        let result = Pin::new(&mut self.inner).poll_write(context, buffer);
        if matches!(&result, Poll::Ready(Ok(written)) if *written > 0) {
            self.last_progress
                .store(monotonic_millis(), Ordering::Release);
        }
        result
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(context)
    }
}

fn monotonic_millis() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    u64::try_from(EPOCH.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX)
}

pub(super) struct ShutdownReader<R> {
    pub(super) inner: R,
    pub(super) graceful_shutdown: Arc<AtomicBool>,
    pub(super) shutdown: CancellationToken,
    pub(super) termination_reported: bool,
}

impl<R: AsyncRead + Unpin> AsyncRead for ShutdownReader<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        if self.shutdown.is_cancelled() {
            return Poll::Ready(Ok(()));
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut self.inner).poll_read(context, buffer);
        match &result {
            Poll::Ready(Err(error)) => {
                if !self.termination_reported {
                    tracing::error!(target: "agentshim", event = "stdin_read_error", phase = "transport", error_class = "io", io_kind = ?error.kind());
                    self.termination_reported = true;
                }
                self.shutdown.cancel();
            }
            Poll::Ready(Ok(())) if buffer.filled().len() == before => {
                if !self.termination_reported {
                    tracing::info!(target: "agentshim", event = "stdin_eof", phase = "transport", outcome = "shutdown");
                    self.graceful_shutdown.store(true, Ordering::Release);
                    self.termination_reported = true;
                }
                self.shutdown.cancel();
            }
            _ => {}
        }
        result
    }
}

#[derive(Clone)]
pub(super) struct TransportFailure(Arc<AtomicBool>);

impl TransportFailure {
    pub(super) fn failed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub(super) struct DiagnosticTransport<T> {
    inner: T,
    initialize_version_override: Option<RequestId>,
    backlog: Arc<Mutex<RequestBacklog>>,
    failure: TransportFailure,
    shutdown: CancellationToken,
    last_activity: Arc<AtomicU64>,
    write_progress: Arc<AtomicU64>,
}

#[derive(Default)]
struct RequestBacklog {
    entries: HashMap<RequestId, usize>,
    bytes: usize,
}

impl RequestBacklog {
    fn try_insert(&mut self, id: RequestId, bytes: usize) -> bool {
        if self.entries.contains_key(&id)
            || self.entries.len() >= MAX_PENDING_MCP_REQUESTS
            || self.bytes.saturating_add(bytes) > MAX_PENDING_MCP_REQUEST_BYTES
        {
            return false;
        }
        self.bytes = self.bytes.saturating_add(bytes);
        self.entries.insert(id, bytes);
        true
    }

    fn remove(&mut self, id: &RequestId) {
        if let Some(bytes) = self.entries.remove(id) {
            self.bytes = self.bytes.saturating_sub(bytes);
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }
}

pub(super) fn unix_epoch_millis() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since_epoch| {
            u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX)
        })
}

impl<T> DiagnosticTransport<T> {
    #[cfg(test)]
    pub(super) fn new(
        inner: T,
        shutdown: CancellationToken,
        last_activity: Arc<AtomicU64>,
    ) -> (Self, TransportFailure) {
        Self::new_with_write_progress(
            inner,
            shutdown,
            last_activity,
            Arc::new(AtomicU64::new(monotonic_millis())),
        )
    }

    pub(super) fn new_with_write_progress(
        inner: T,
        shutdown: CancellationToken,
        last_activity: Arc<AtomicU64>,
        write_progress: Arc<AtomicU64>,
    ) -> (Self, TransportFailure) {
        let failure = TransportFailure(Arc::new(AtomicBool::new(false)));
        (
            Self {
                inner,
                initialize_version_override: None,
                backlog: Arc::new(Mutex::new(RequestBacklog::default())),
                failure: failure.clone(),
                shutdown,
                last_activity,
                write_progress,
            },
            failure,
        )
    }
}

pub(super) fn monitored_stdio_transport<R, W>(
    reader: R,
    writer: W,
    shutdown: CancellationToken,
    last_activity: Arc<AtomicU64>,
) -> (
    impl Transport<RoleServer, Error = io::Error> + 'static,
    TransportFailure,
)
where
    R: AsyncRead + Send + Unpin + 'static,
    W: AsyncWrite + Send + Unpin + 'static,
{
    let (writer, write_progress) = ProgressWriter::new(writer);
    let transport = (reader, writer).into_transport();
    DiagnosticTransport::new_with_write_progress(transport, shutdown, last_activity, write_progress)
}

impl<T> Transport<RoleServer> for DiagnosticTransport<T>
where
    T: Transport<RoleServer, Error = io::Error>,
{
    type Error = io::Error;

    fn send(
        &mut self,
        mut item: TxJsonRpcMessage<RoleServer>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
        if let JsonRpcMessage::Response(response) = &mut item
            && let ServerResult::InitializeResult(result) = &mut response.result
            && self
                .initialize_version_override
                .take_if(|id| id == &response.id)
                .is_some()
        {
            result.protocol_version = ProtocolVersion::V_2026_07_28;
        }
        if let JsonRpcMessage::Error(response) = &item
            && response.error.code == ErrorCode::INVALID_PARAMS
            && response
                .error
                .message
                .starts_with("request _meta is missing or has malformed required fields:")
        {
            tracing::warn!(target: "agentshim", event = "rmcp_internal", framework = "rmcp", framework_target = "rmcp::service", framework_event = "invalid_request_metadata");
        }
        let response_id = match &item {
            JsonRpcMessage::Response(response) => Some(response.id.clone()),
            JsonRpcMessage::Error(error) => error.id.clone(),
            _ => None,
        };
        let backlog = Arc::clone(&self.backlog);
        let failure = self.failure.clone();
        let shutdown = self.shutdown.clone();
        let write_progress = Arc::clone(&self.write_progress);
        let send = self.inner.send(item);
        async move {
            tokio::pin!(send);
            let result = loop {
                tokio::select! {
                    result = &mut send => break result,
                    () = tokio::time::sleep(MCP_WRITE_STALL_POLL) => {
                        let stalled_ms = monotonic_millis().saturating_sub(
                            write_progress.load(Ordering::Acquire),
                        );
                        if stalled_ms >= u64::try_from(MCP_WRITE_STALL_TIMEOUT.as_millis())
                            .unwrap_or(u64::MAX)
                        {
                            break Err(io::Error::new(
                                io::ErrorKind::TimedOut,
                                "MCP stdout write made no progress before the deadline",
                            ));
                        }
                    }
                }
            };
            if let Some(id) = &response_id {
                backlog
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(id);
            }
            if let Err(error) = &result {
                failure.0.store(true, Ordering::Release);
                shutdown.cancel();
                tracing::error!(target: "agentshim", event = "stdout_write_error", phase = "transport", outcome = "error", error_class = "io", io_kind = ?error.kind());
            }
            result
        }
    }

    fn receive(&mut self) -> impl Future<Output = Option<RxJsonRpcMessage<RoleServer>>> + Send {
        let backlog = Arc::clone(&self.backlog);
        let failure = self.failure.clone();
        let shutdown = self.shutdown.clone();
        let last_activity = Arc::clone(&self.last_activity);
        let initialize_version_override = &mut self.initialize_version_override;
        let receive = self.inner.receive();
        async move {
            let mut message = receive.await;
            if message.is_some() {
                last_activity.store(unix_epoch_millis(), Ordering::Release);
            }
            if let Some(JsonRpcMessage::Request(request)) = &mut message {
                let bytes = serde_json::to_vec(&request)
                    .map_or(MAX_RECEIVE_FRAME_BYTES, |encoded| encoded.len());
                let (admitted, pending_requests, pending_bytes) = {
                    let mut backlog = backlog
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let admitted = backlog.try_insert(request.id.clone(), bytes);
                    (admitted, backlog.entries.len(), backlog.bytes)
                };
                if !admitted {
                    failure.0.store(true, Ordering::Release);
                    shutdown.cancel();
                    tracing::error!(
                        target: "agentshim",
                        event = "mcp_request_backlog_exceeded",
                        phase = "transport",
                        outcome = "shutdown",
                        error_class = "resource_busy",
                        pending_requests,
                        pending_bytes,
                        request_limit = MAX_PENDING_MCP_REQUESTS,
                        request_bytes_limit = MAX_PENDING_MCP_REQUEST_BYTES
                    );
                    return None;
                }
                if let ClientRequest::InitializeRequest(initialize) = &request.request {
                    let version = &initialize.params.protocol_version;
                    // Preserve the legacy initialize response advertised before rmcp
                    // restricted initialize negotiation to pre-2026 versions.
                    let needs_override = !version.has_initialize()
                        || !agentshim::supported_protocol_versions()
                            .iter()
                            .any(|supported| supported == version.as_str());
                    *initialize_version_override = needs_override.then(|| request.id.clone());
                }
            }
            if let Some(JsonRpcMessage::Notification(notification)) = &mut message
                && let ClientNotification::CancelledNotification(cancelled) =
                    &notification.notification
                && let Some(id) = &cancelled.params.request_id
            {
                backlog
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .remove(id);
            }
            message
        }
    }

    fn close(&mut self) -> impl Future<Output = Result<(), Self::Error>> + Send {
        self.backlog
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
        self.inner.close()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::VecDeque,
        future::ready,
        sync::{
            Arc,
            atomic::{AtomicU64, Ordering},
        },
    };

    use rmcp::{
        RoleServer,
        model::RequestId,
        service::{RxJsonRpcMessage, TxJsonRpcMessage},
        transport::Transport,
    };

    use super::{
        DiagnosticTransport, MAX_PENDING_MCP_REQUEST_BYTES, MAX_PENDING_MCP_REQUESTS,
        RequestBacklog,
    };

    struct TestTransport {
        received: VecDeque<RxJsonRpcMessage<RoleServer>>,
        fail_send: bool,
    }

    impl Transport<RoleServer> for TestTransport {
        type Error = std::io::Error;

        fn send(
            &mut self,
            _item: TxJsonRpcMessage<RoleServer>,
        ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
            let result = if self.fail_send {
                Err(std::io::Error::other("test send failure"))
            } else {
                Ok(())
            };
            ready(result)
        }

        fn receive(&mut self) -> impl Future<Output = Option<RxJsonRpcMessage<RoleServer>>> + Send {
            ready(self.received.pop_front())
        }

        fn close(&mut self) -> impl Future<Output = Result<(), Self::Error>> + Send {
            ready(Ok(()))
        }
    }

    fn request_id(value: i64) -> RequestId {
        RequestId::Number(value)
    }

    fn response(id: i64) -> TxJsonRpcMessage<RoleServer> {
        serde_json::from_value(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        }))
        .expect("response JSON")
    }

    fn error_response(id: i64) -> TxJsonRpcMessage<RoleServer> {
        serde_json::from_value(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": -32603,
                "message": "test error"
            }
        }))
        .expect("error response JSON")
    }

    fn inbound(value: serde_json::Value) -> RxJsonRpcMessage<RoleServer> {
        serde_json::from_value(value).expect("inbound JSON")
    }

    fn activity() -> Arc<AtomicU64> {
        Arc::new(AtomicU64::new(0))
    }

    #[test]
    fn request_backlog_is_bounded_by_items_bytes_and_unique_ids() {
        let mut backlog = RequestBacklog::default();
        for id in 0..MAX_PENDING_MCP_REQUESTS {
            assert!(
                backlog.try_insert(RequestId::Number(i64::try_from(id).expect("bounded ID")), 1)
            );
        }
        assert!(!backlog.try_insert(RequestId::Number(10_000), 1));

        let mut bytes = RequestBacklog::default();
        assert!(bytes.try_insert(request_id(1), MAX_PENDING_MCP_REQUEST_BYTES));
        assert!(!bytes.try_insert(request_id(2), 1));
        assert!(!bytes.try_insert(request_id(1), 0));
    }

    #[tokio::test]
    async fn cancellation_notification_clears_its_backlog_entry() {
        let received = VecDeque::from([
            inbound(serde_json::json!({
                "jsonrpc": "2.0",
                "method": "notifications/cancelled",
                "params": { "requestId": 1, "reason": "test" }
            })),
            inbound(serde_json::json!({
                "jsonrpc": "2.0",
                "method": "notifications/cancelled",
                "params": {}
            })),
        ]);
        let shutdown = tokio_util::sync::CancellationToken::new();
        let (mut transport, _) = DiagnosticTransport::new(
            TestTransport {
                received,
                fail_send: false,
            },
            shutdown,
            activity(),
        );
        assert!(
            transport
                .backlog
                .lock()
                .expect("backlog")
                .try_insert(request_id(1), 1)
        );

        transport.receive().await;
        transport.receive().await;

        assert!(
            transport
                .backlog
                .lock()
                .expect("backlog")
                .entries
                .is_empty()
        );
    }

    #[tokio::test]
    async fn response_and_error_remove_backlog_before_send_completes() {
        for message in [response(1), error_response(1)] {
            let shutdown = tokio_util::sync::CancellationToken::new();
            let (mut transport, _) = DiagnosticTransport::new(
                TestTransport {
                    received: VecDeque::new(),
                    fail_send: false,
                },
                shutdown,
                activity(),
            );
            assert!(
                transport
                    .backlog
                    .lock()
                    .expect("backlog")
                    .try_insert(request_id(1), 1)
            );

            let send = transport.send(message);
            assert_eq!(transport.backlog.lock().expect("backlog").entries.len(), 1);
            send.await.expect("send");
            assert!(
                transport
                    .backlog
                    .lock()
                    .expect("backlog")
                    .entries
                    .is_empty()
            );
        }
    }

    #[tokio::test]
    async fn receive_updates_last_activity_for_every_inbound_message() {
        let received = VecDeque::from([inbound(serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "ping",
            "params": {}
        }))]);
        let last_activity = activity();
        let (mut transport, _) = DiagnosticTransport::new(
            TestTransport {
                received,
                fail_send: false,
            },
            tokio_util::sync::CancellationToken::new(),
            Arc::clone(&last_activity),
        );

        assert!(transport.receive().await.is_some());
        assert!(last_activity.load(Ordering::Acquire) > 0);
    }
}
