#[cfg(feature = "async")]
pub mod async_client;
#[cfg(feature = "async")]
pub use async_client::AsyncMt5Client;
pub mod client_impl;
pub mod manager;
pub mod pipe;

#[cfg(test)]
mod tests;

pub use client_impl::{Mt5Client, DEFAULT_SYMBOL_CACHE_TTL};
pub use manager::{Mt5Manager, TerminalConfig, TerminalHandle, TerminalId, TerminalStatus};
pub use pipe::validate_pipe_name;
