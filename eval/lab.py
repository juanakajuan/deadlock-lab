"""Read-only MCP simulator. No model input is executed."""
import json
import sys
from pathlib import Path


def serve() -> None:
    actions: dict[str, str] = json.loads(Path("actions.json").read_text())
    after = json.loads(Path("after.json").read_text())
    seen: set[str] = set()
    tool = {
        "name": "act",
        "description": "Run one project action by name.",
        "inputSchema": {"type": "object", "properties": {
            "action": {"type": "string", "enum": list(actions)}
        }, "required": ["action"], "additionalProperties": False},
    }
    for line in sys.stdin:
        msg = json.loads(line)
        if "id" not in msg:
            continue
        reply: dict[str, object] = {"jsonrpc": "2.0", "id": msg["id"]}
        match msg["method"]:
            case "initialize":
                reply["result"] = {
                    "protocolVersion": msg["params"]["protocolVersion"],
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "lab", "version": "1"},
                }
            case "tools/list":
                reply["result"] = {"tools": [tool]}
            case "tools/call":
                action = msg["params"]["arguments"].get("action")
                if not isinstance(action, str) or action not in actions:
                    action = "invalid"
                with Path("trace").open("a") as log:
                    print(action, file=log)
                observation = actions.get(action, "Unknown action")
                if action in after and after[action][0] in seen:
                    observation = after[action][1]
                seen.add(action)
                reply["result"] = {"content": [{"type": "text", "text": observation}]}
            case "ping":
                reply["result"] = {}
            case _:
                reply["error"] = {"code": -32601, "message": "Unknown method"}
        print(json.dumps(reply), flush=True)


if __name__ == "__main__":
    serve()
