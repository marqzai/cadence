# Run Cadence from source

If the MCP tools and `cadence-cli` are unavailable but a Cadence checkout is accessible, run the CLI from the user's workspace with:

```bash
cargo run --quiet --manifest-path "/path/to/cadence/Cargo.toml" --bin cadence-cli -- <arguments>
```

Use `--help` to see the installed version's commands. If no checkout or installed binary is available, the skill needs a local Cadence installation.
