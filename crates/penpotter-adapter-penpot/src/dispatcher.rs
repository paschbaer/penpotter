//! The Penpot tool dispatcher: maps one MCP tool call onto one Penpot RPC,
//! runs it through the [`PenpotHttp`] port and projects the answer back.

use std::sync::Arc;

use penpotter_core::progress::ProgressSink;
use penpotter_core::{ErrorCode, PenpotterError, ProgressEvent, ToolDispatcher};
use serde_json::Value;

use crate::config::PenpotConfig;
use crate::response;
use crate::library;
use crate::rpc::{self, PenpotCommand};
use crate::shapes;
use crate::transport::{BodyEncoding, PenpotHttp, PenpotRequest};

/// Dispatches the Penpot REST tools (`penpot_*`).
///
/// Missing credentials are not a construction failure: the dispatcher is built
/// once at the composition root and reports
/// [`ErrorCode::ConfigurationMissing`] per call until a token is configured.
pub struct PenpotDispatcher {
    http: Arc<dyn PenpotHttp>,
    credentials: Result<PenpotConfig, PenpotterError>,
}

impl PenpotDispatcher {
    pub fn new(http: Arc<dyn PenpotHttp>, config: PenpotConfig) -> Self {
        Self {
            http,
            credentials: Ok(config),
        }
    }

    /// Resolves the credentials through an injected lookup (testable).
    pub fn from_lookup<F>(http: Arc<dyn PenpotHttp>, lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        Self {
            http,
            credentials: PenpotConfig::from_lookup(lookup),
        }
    }

    /// Resolves the credentials from the process environment.
    pub fn from_env(http: Arc<dyn PenpotHttp>) -> Self {
        Self::from_lookup(http, |key| std::env::var(key).ok())
    }

    fn dispatch(
        &self,
        command: PenpotCommand,
        args: &Value,
        sink: Option<ProgressSink>,
    ) -> Result<Value, PenpotterError> {
        let config = self.credentials.clone()?;
        let body = rpc::build_body(command, args)?;
        emit(
            &sink,
            0,
            format!("penpot: {} requested", command.rpc_name()),
        );
        let request = PenpotRequest {
            url: config.endpoint(command.rpc_name()),
            token: config.token().to_string(),
            body,
            encoding: BodyEncoding::Json,
            accept: BodyEncoding::Json,
        };
        let response = match self.http.post_json(&request) {
            Ok(response) => response,
            Err(error) => {
                return Err(response::with_url(
                    response::from_transport_error(error),
                    &request.url,
                ))
            }
        };
        emit(
            &sink,
            1,
            format!(
                "penpot: {} answered with HTTP {}",
                command.rpc_name(),
                response.status
            ),
        );
        response::map_response(&response)
            .map_err(|error| response::with_url(error, &request.url))
    }

    /// Runs one composite tool (a shape or a library read): it reads the file
    /// and answers a bounded payload; a shape write verifies by reading the
    /// file back.
    fn dispatch_composite(
        &self,
        name: &str,
        args: &Value,
        sink: Option<ProgressSink>,
        call: fn(&dyn PenpotHttp, &PenpotConfig, &str, &Value) -> Result<Value, PenpotterError>,
    ) -> Result<Value, PenpotterError> {
        let config = self.credentials.clone()?;
        emit(&sink, 0, format!("penpot: {name} requested"));
        let payload = call(self.http.as_ref(), &config, name, args)?;
        emit(&sink, 1, format!("penpot: {name} answered"));
        Ok(response::text_result(&payload))
    }
}

impl ToolDispatcher for PenpotDispatcher {
    fn call(&self, name: &str, args: &Value, _meta: &Value, sink: Option<ProgressSink>) -> Value {
        if shapes::is_tool(name) {
            return match self.dispatch_composite(name, args, sink, shapes::call) {
                Ok(result) => result,
                Err(error) => error.to_tool_result(),
            };
        }
        if library::is_tool(name) {
            return match self.dispatch_composite(name, args, sink, library::call) {
                Ok(result) => result,
                Err(error) => error.to_tool_result(),
            };
        }
        match PenpotCommand::from_tool_name(name) {
            Some(command) => match self.dispatch(command, args, sink) {
                Ok(result) => result,
                Err(error) => error.to_tool_result(),
            },
            None => PenpotterError::new(
                ErrorCode::ToolNotFound,
                format!("tool {name} is not a Penpot REST command"),
                false,
            )
            .to_tool_result(),
        }
    }
}

fn emit(sink: &Option<ProgressSink>, progress: usize, message: String) {
    if let Some(sink) = sink {
        sink(ProgressEvent::new(progress, 1, message));
    }
}
