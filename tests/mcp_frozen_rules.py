"""Rules for the frozen MCP parity goldens.

VOLATILE: (Python tool name, top-level key) pairs dropped from goldens and from Rust responses alike.
Two Python runs 26 s apart differed only there: the preset store path (a per-run temp dir) and the
random key and ciphertext of a private share (`project_share_export`, mode "contract": shape only).

PENDING: Python tools whose Rust port is not published yet, with the lane that owns it. A fixture of
such a tool is reported as pending (never skipped) until the tool appears in Rust's tools/list, then
it is checked like any other. The port ledger's `pending` entries count as pending too.
"""

VOLATILE = {("import_preset_save", "path")}

PENDING = {}
