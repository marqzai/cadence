//! cadence-mcp: Model Context Protocol (MCP) JSON-RPC 2.0 server over stdio.

fn main() {
    if let Err(e) = cadence::mcp::run_stdio() {
        eprintln!("cadence-mcp error: {e}");
        std::process::exit(1);
    }
}
