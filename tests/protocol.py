"""Headless checks for the packaged stdio executable. No network or AI account."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

exe = Path(sys.argv[1]).resolve()
requests = [
    dict(id=1, method="initialize", params={"protocolVersion": "2025-11-25",
         "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}),
    dict(method="notifications/initialized"),
    dict(id=2, method="tools/list"),
    dict(id=3, method="tools/call", params={"name": "editor_context", "arguments": {}}),
    dict(id=4, method="tools/call", params={"name": "exec", "arguments": {}}),
    dict(id=5, method="ping")
]
payload = "".join(json.dumps(dict(jsonrpc="2.0", **r)) + "\n" for r in requests)
with tempfile.TemporaryDirectory() as home:
    reply = subprocess.run([exe, "--mcp", home], text=True, input=payload, check=True,
                           capture_output=True, timeout=15, env={**os.environ, "HOME": home})
messages = [json.loads(line) for line in reply.stdout.splitlines()]
assert [r["id"] for r in messages] == [1, 2, 3, 4, 5]
assert messages[0]["result"]["protocolVersion"] == "2025-11-25"
assert {t["name"] for t in messages[1]["result"]["tools"]} == {
    "list_open_files", "editor_context", "read_file", "propose_edit"
}
assert messages[2]["result"]["isError"]
assert messages[3]["error"]["code"] == -32602
assert messages[4]["result"] == {}
print("MCP stdio checks passed")
