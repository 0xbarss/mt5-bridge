pub mod connection;
pub mod named_pipe;

pub use connection::{
    ConnectionConfig, PipeConnection, RequestOutcome, TransportEvent, DEFAULT_EVENT_QUEUE_CAPACITY,
};
pub use named_pipe::{connect_named_pipe, pipe_path_from_name};
