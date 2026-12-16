"""Live acceptance test. Never send messages or print account data."""

from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
import json
import subprocess
import time


def headers(role):
    return json.loads(subprocess.check_output(["scripts/headers", role]))


def post(auth, method, params, **extra):
    body = json.dumps(dict(jsonrpc="2.0", id=1, method=method, params=params))
    h = {
        "Content-Type": "application/json",
        "Accept": "application/json, text/event-stream",
        **auth,
        **extra,
    }
    c = HTTPConnection("127.0.0.1", 8739, timeout=35)
    try:
        c.request("POST", "/mcp", body, h)
        r = c.getresponse()
        data = r.read().decode()
        if r.status != 200:
            return r.status, {}
        if "text/event-stream" in r.getheader("Content-Type", ""):
            data = next(
                x[5:]
                for x in data.splitlines()
                if x.startswith("data:") and x[5:].strip()
            )
        return r.status, json.loads(data)
    finally:
        c.close()


def client(role):
    auth = headers(role)
    status, init = post(
        auth,
        "initialize",
        dict(
            protocolVersion="2025-06-18",
            capabilities={},
            clientInfo=dict(name="acceptance", version="1"),
        ),
    )
    assert status == 200 and "result" in init, (
        "initialize",
        status,
        init.get("error", {}).get("code"),
    )
    status, tools = post(auth, "tools/list", {})
    assert "result" in tools, ("list", status, tools.get("error", {}).get("code"))
    names = {t["name"] for t in tools["result"]["tools"]}
    assert "max_read_messages" in names
    assert ("max_send_message" in names) == (role == "full")
    assert len(names) == (38 if role == "full" else 20), len(names)
    if role == "readonly":
        for method, field in (
            ("resources/list", "resources"),
            ("prompts/list", "prompts"),
        ):
            status, reply = post(auth, method, {})
            assert status == 200 and ("error" in reply or reply["result"][field] == [])
        _, reply = post(auth, "tools/list", {}, **{"Mcp-Session-Id": "shared"})
        assert "error" in reply or len(reply["result"]["tools"]) == 20
        status, denied = post(
            auth, "tools/call", dict(name="max_send_message", arguments={})
        )
        assert "denied" in denied.get("error", {}).get("message", "")
    start = time.monotonic()
    status, response = post(
        auth, "tools/call", dict(name="max_list_chats", arguments={"limit": 1})
    )
    assert "result" in response and not response["result"].get("isError"), (
        "chats",
        status,
        response.get("error", {}).get("code"),
    )
    assert "chats" in response["result"]["structuredContent"]
    return role, len(names), round((time.monotonic() - start) * 1000)


if __name__ == "__main__":
    assert post({}, "tools/list", {})[0] in (401, 403)
    assert post({"Authorization": "Bearer invalid"}, "tools/list", {})[0] == 401
    assert (
        post(headers("readonly"), "tools/list", {}, Origin="https://example.org")[0]
        == 403
    )
    assert post(headers("readonly"), "tools/list", {}, Host="example.org")[0] in (
        400,
        403,
        421,
    )
    with ThreadPoolExecutor(max_workers=4) as pool:
        print(
            "role, tool count, list_chats ms:",
            list(pool.map(client, ["full", "readonly"] * 2)),
        )
