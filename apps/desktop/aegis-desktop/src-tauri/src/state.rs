use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::agent::running::RunningTurns;
use crate::http::client::HttpClient;
// `LogGuard`, `LogSubmitter`, `TraceIdGenerator` all live in the
// `logging_utils` workspace crate (Cargo name `logging-utils`, reached
// as `logging_utils::*` because Rust replaces `-` with `_`).
// `crate::trace_id_setup` only owns `load_or_create` and
// `DEVICE_PREFIX_FILE_NAME`; the type itself comes from `logging_utils`.
use logging_utils::{LogGuard, LogSubmitter, TraceIdGenerator};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Caller {
    User,
    Agent,
    System,
}

impl std::fmt::Display for Caller {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Caller::User => f.write_str("user"),
            Caller::Agent => f.write_str("agent"),
            Caller::System => f.write_str("system"),
        }
    }
}

pub struct RequestContext {
    pub trace_id: String,
    pub caller: Caller,
}

/// The application's shared state.
///
/// It is `Clone` because the agent's tools have to **own** it: a tool's
/// handler is `Send + Sync + 'static`, so it cannot borrow the state
/// the command holds — it holds a share of it instead. The submitter
/// and the guard are not `Clone` themselves, so they live behind an
/// `Arc`; the client and the trace id generator are cheap to copy.
#[derive(Clone)]
pub struct SharedAppState {
    http_client: Arc<HttpClient>,
    trace_id_generator: TraceIdGenerator,
    log_submitter: Arc<LogSubmitter>,
    log_guard: Arc<LogGuard>,
    /// The turns that are running, what they have said, and how to stop
    /// them.
    ///
    /// The channel between the desktop and the webview runs one way, so
    /// a stop cannot be a closed channel: it is a command, and this is
    /// what makes it routable. And a turn that is running belongs to
    /// the desktop rather than to the view showing it, so that the user
    /// may look away without the reply being lost.
    turns: RunningTurns,
}

impl SharedAppState {
    pub fn new(
        http_client: HttpClient,
        trace_id_generator: TraceIdGenerator,
        log_submitter: LogSubmitter,
        log_guard: LogGuard,
    ) -> Self {
        Self {
            http_client: Arc::new(http_client),
            trace_id_generator,
            log_submitter: Arc::new(log_submitter),
            log_guard: Arc::new(log_guard),
            turns: RunningTurns::default(),
        }
    }

    pub fn http_client(&self) -> &HttpClient {
        &self.http_client
    }

    pub fn trace_id_generator(&self) -> &TraceIdGenerator {
        &self.trace_id_generator
    }

    pub fn log_submitter(&self) -> &LogSubmitter {
        &self.log_submitter
    }

    /// The turns that are running, what they have said, and how to
    /// stop them.
    pub fn turns(&self) -> &RunningTurns {
        &self.turns
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging_utils::TraceIdGenerator;

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore};

    #[test]
    fn display_is_lowercase() {
        assert_eq!(format!("{}", Caller::User), "user");
        assert_eq!(format!("{}", Caller::Agent), "agent");
        assert_eq!(format!("{}", Caller::System), "system");
    }

    #[test]
    fn serializes_snake_case() {
        assert_eq!(serde_json::to_string(&Caller::User).unwrap(), "\"user\"");
        assert_eq!(serde_json::to_string(&Caller::Agent).unwrap(), "\"agent\"");
        assert_eq!(
            serde_json::to_string(&Caller::System).unwrap(),
            "\"system\""
        );
    }

    /// The agent's tools own a share of the state, so the state has to
    /// be cloneable. This is a compile-time assertion as much as a
    /// runtime one: it fails to build if the state stops being `Clone`.
    #[test]
    fn the_state_can_be_shared_with_a_tool() {
        fn assert_clone<T: Clone>(_: &T) {}
        fn assert_send_sync<T: Send + Sync>(_: &T) {}

        let temp = tempfile::tempdir().unwrap();
        let submitter = logging_utils::LogSubmitter::new(logging_utils::LogSubmitterConfig::new(
            "test".to_owned(),
            Arc::new(NoopSender),
            temp.path().join("pending"),
        ))
        .expect("the submitter starts");
        let guard = logging_utils::init_tracing(
            &logging_utils::LoggingConfig {
                log_dir: temp.path().join("logs"),
                file_name_prefix: "aegis-desktop-test.log".to_owned(),
            },
            Vec::new(),
        )
        .expect("the tracing installs");
        let state = SharedAppState::new(
            HttpClient::new(
                "http://localhost:1".to_owned(),
                Arc::new(MemoryStore::default()),
            ),
            TraceIdGenerator::new(None),
            submitter,
            guard,
        );

        assert_clone(&state);
        assert_send_sync(&state);

        // A share of the state is what a tool's handler holds, and the
        // two shares reach the same client.
        let shared = Arc::new(state.clone());
        assert_eq!(
            shared.http_client().base_url(),
            state.http_client().base_url()
        );
    }

    /// A sender that throws the batches away.
    #[derive(Debug)]
    struct NoopSender;

    #[async_trait::async_trait]
    impl logging_utils::LogSender for NoopSender {
        async fn send(
            &self,
            _batch_id: &str,
            _log_entries: Vec<String>,
        ) -> Result<(), logging_utils::SubmitterError> {
            Ok(())
        }
    }
}
