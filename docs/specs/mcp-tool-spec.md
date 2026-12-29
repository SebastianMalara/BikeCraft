# BikeCraft MCP provider tool spec

A provider crate keeps its manifest at `crates/<crate>/mcp/tools.json` and embeds it at compile time. Version 1 uses [JSON Schema draft 2020-12](mcp-tool-spec.schema.json).

```json
{
  "spec_version": 1,
  "provider": "atelier",
  "definitions": {
    "AtelierProject": {"type": "object"}
  },
  "tools": [
    {
      "name": "atelier_project_load",
      "description": "Load an Atelier project.",
      "input_schema": {
        "type": "object",
        "properties": {"project": {"$ref": "#/$defs/AtelierProject"}},
        "required": ["project"],
        "additionalProperties": false
      },
      "output_schema": {"type": "object"},
      "definitions": ["AtelierProject"],
      "keep_null": []
    }
  ]
}
```

Provider IDs and tool names use lowercase ASCII letters, digits and underscores and start with a letter. Every tool name begins with its provider ID followed by an underscore and a nonempty suffix. The registry loads the built-in tools first, then validates and loads each provider in order. It refuses duplicate tool names, including collisions with built-in tools.

Each manifest declares its version, provider ID and tools. Each tool declares a name, a short description and an object input schema. The optional tool-level `definitions` list selects named schemas from the manifest and installs them as `$defs` in the input and optional output schemas. When importing definitions this way, declare all `$defs` in the manifest's top-level `definitions`. The CLI exposes the schemas as `inputSchema` and `outputSchema` on `tools/list`.

The CLI validates the request against the input schema, then passes declared top-level properties to the provider. Omitted properties use their schema defaults when present. Nulls are kept for properties named in the optional `keep_null` list. The prepared arguments must also satisfy the input schema. When a tool declares an output schema, the CLI validates successful responses and publishes them as structured MCP content with a JSON text copy.

A provider exports two symbols without depending on `bikecraft-cli`.

```rust
pub const MCP_TOOLS: &str = include_str!("../mcp/tools.json");

pub fn mcp_call(
    name: &str,
    arguments: serde_json::Value,
) -> Result<serde_json::Value, String> {
    match name {
        "atelier_project_load" => Ok(arguments["project"].clone()),
        _ => Err("Unknown Atelier tool.".into()),
    }
}
```

Keep provider calls pure or operate only on supplied inputs. Return user-safe errors with no paths or raw parser output. Host services require a main-line adapter. To connect a provider, the main-line owner adds the provider dependency to `crates/bikecraft-cli/Cargo.toml` and adds `(provider_id, MCP_TOOLS, mcp_call)` to `PROVIDERS` in `registry.rs`.
