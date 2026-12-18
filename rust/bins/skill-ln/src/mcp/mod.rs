pub mod protocol;
pub mod envelope;
pub mod schemas;
pub mod tools;
pub mod server;

pub use protocol::{JsonRpcRequest, JsonRpcResponse, JsonRpcError};
pub use envelope::{McpEnvelope, make_envelope, format_mcp_response};
pub use tools::{execute_tool, execute_tool_with_pool, list_registered_tools};
pub use server::{
    handle_jsonrpc_request, handle_jsonrpc_request_with_pool, run_stdio_server,
    run_stdio_server_with_io, JcaSessionPool,
};
