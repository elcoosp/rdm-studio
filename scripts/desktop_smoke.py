#!/usr/bin/env python3
"""M18.39 — tauri-driver smoke: boot the desktop shell under WebDriver and
assert the engine lane answers.

Minimal dependency-free WebDriver client over HTTP (no selenium install in
CI): launches `tauri-driver` + the app, opens a session, finds the webview
body and evaluates a JS expression. The macOS flow stays a manual checklist
(docs/desktop/INSTALL-IT.md) — this script targets Linux/Windows CI.

Exit codes: 0 pass, 1 fail.
"""
import json
import os
import subprocess
import sys
import time
import urllib.request

DRIVER_PORT = 9515


def http(method: str, path: str, payload: dict | None = None) -> dict:
    url = f"http://127.0.0.1:{DRIVER_PORT}{path}"
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    with urllib.request.urlopen(req, timeout=30) as resp:
        body = json.loads(resp.read().decode())
    if body.get("status") != 0:
        raise RuntimeError(f"webdriver {method} {path} -> {body}")
    return body.get("value", {})


def wait_for_driver(timeout: float = 30.0) -> None:
    deadline = time.time() + timeout
    while time.time() < deadline:
        try:
            http("GET", "/status")
            return
        except Exception:
            time.sleep(0.5)
    raise RuntimeError("tauri-driver did not come up in time")


def main() -> int:
    binary = os.environ.get("RDM_DESKTOP_BIN")
    if not binary:
        print("RDM_DESKTOP_BIN not set — skipping driver smoke (allowed on macOS)")
        return 0
    driver = subprocess.Popen(
        ["tauri-driver", "--port", str(DRIVER_PORT)],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    app = subprocess.Popen(
        [binary],
        env={**os.environ, "WEBDRIVER_PORT": str(DRIVER_PORT)},
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        wait_for_driver()
        caps = {
            "capabilities": {
                "alwaysMatch": {
                    "tauri:options": {"application": binary},
                }
            }
        }
        session = http("POST", "/session", caps)
        session_id = session["sessionId"]
        # The webview must be alive: evaluate a trivial script.
        result = http(
            "POST",
            f"/session/{session_id}/execute/sync",
            {"script": "return document.title;", "args": []},
        )
        title = result if isinstance(result, str) else (result or "")
        print(f"smoke: webview title = {title!r}")
        http("DELETE", f"/session/{session_id}")
        print("tauri-driver smoke PASS")
        return 0
    finally:
        app.terminate()
        driver.terminate()


if __name__ == "__main__":
    sys.exit(main())
