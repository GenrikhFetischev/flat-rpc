/// A request ends when its reply is queued or the connection drops the task.
pub(crate) struct Observation {
    #[cfg(feature = "tracing")]
    span: tracing::Span,
    #[cfg(feature = "tracing")]
    success: bool,
}

impl Observation {
    pub(crate) fn start(_id: u32) -> Self {
        #[cfg(feature = "tracing")]
        {
            let span = tracing::info_span!("flat_rpc.call", id = _id);
            tracing::info!(parent: &span, phase = "request");
            Self {
                span,
                success: false,
            }
        }
        #[cfg(not(feature = "tracing"))]
        Self {}
    }

    pub(crate) fn queued(&mut self, _success: bool) {
        #[cfg(feature = "tracing")]
        {
            self.success = _success;
        }
    }
}

#[cfg(feature = "tracing")]
impl Drop for Observation {
    fn drop(&mut self) {
        let phase = if self.success { "response" } else { "error" };
        tracing::info!(parent: &self.span, phase = phase);
    }
}
