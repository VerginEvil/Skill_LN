#!/usr/bin/env python3
"""
ln_studio_skill/tools/capture_oob.py
Windows 'oob://' Protocol Handler Callback Dispatcher.

Invoked automatically by Windows when a web browser navigates to 'oob://localhost/lnstudio?code=...'.
Extracts the authorization code and optional state, writes JSON payload to pending token signal files
(.pending_code_global.txt and matching .pending_code_<env>.txt), and displays a clean success page.
"""

import json
import re
import sys
import tempfile
import time
import urllib.parse
import webbrowser
from pathlib import Path
from typing import Optional, Tuple


def parse_oob_uri(raw_uri: str) -> Tuple[str, Optional[str]]:
    """Extracts (code, state) from an oob:// or http:// redirect URI."""
    text = (raw_uri or "").strip()
    if not text:
        return "", None

    parsed = urllib.parse.urlparse(text)
    qs = urllib.parse.parse_qs(parsed.query)
    code = qs.get("code", [""])[0].strip()
    state = qs.get("state", [None])[0]
    if isinstance(state, str):
        state = state.strip() or None

    if not code and "code=" in text:
        m = re.search(r"[?&]code=([^&#\s]+)", text)
        if m:
            code = urllib.parse.unquote(m.group(1)).strip()

    if not state and "state=" in text:
        m_st = re.search(r"[?&]state=([^&#\s]+)", text)
        if m_st:
            state = urllib.parse.unquote(m_st.group(1)).strip() or None

    return code, state


def write_captured_code(
    code: str,
    state: Optional[str] = None,
    cache_dir: Optional[Path] = None,
) -> Path:
    """Writes captured OOB authorization code JSON to global and matching per-env pending files."""
    target_dir = cache_dir or (Path.home() / ".ln_studio" / "tokens")
    target_dir.mkdir(parents=True, exist_ok=True)

    payload = json.dumps(
        {
            "code": code,
            "state": state,
            "captured_at": time.time(),
        }
    )

    # Match any registered .pending_auth_<env>.json session
    matched_envs = set()
    for auth_file in target_dir.glob(".pending_auth_*.json"):
        try:
            meta = json.loads(auth_file.read_text(encoding="utf-8"))
            env_name = str(meta.get("workspace") or "").strip()
            meta_state = str(meta.get("state") or "").strip() or None
            if env_name and (not state or not meta_state or meta_state == state):
                matched_envs.add(env_name)
        except Exception:
            pass

    for env_name in matched_envs:
        safe = "".join(c if (c.isalnum() or c in ".-_") else "_" for c in env_name)
        try:
            (target_dir / f".pending_code_{safe}.txt").write_text(payload, encoding="utf-8")
        except Exception:
            pass

    for p_file in target_dir.glob(".pending_code_*.txt"):
        if p_file.name == ".pending_code_global.txt":
            continue
        try:
            p_file.write_text(payload, encoding="utf-8")
        except Exception:
            pass

    global_file = target_dir / ".pending_code_global.txt"
    global_file.write_text(payload, encoding="utf-8")
    return global_file


def main():
    if len(sys.argv) < 2:
        sys.exit(0)

    raw_uri = sys.argv[1].strip()
    if not raw_uri:
        sys.exit(0)

    code, state = parse_oob_uri(raw_uri)
    if not code:
        sys.exit(0)

    write_captured_code(code=code, state=state)

    html_content = """<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <title>Infor LN Studio - Login Successful</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
               background: #f4f6f8; color: #1a202c; display: flex; align-items: center; justify-content: center; height: 80vh; margin: 0; }
        .card { background: white; padding: 40px; border-radius: 12px; box-shadow: 0 4px 20px rgba(0,0,0,0.08); text-align: center; max-width: 480px; }
        .check { width: 64px; height: 64px; border-radius: 50%; background: #ebfbee; color: #2b8a3e; font-size: 36px; line-height: 64px; margin: 0 auto 20px; }
        h1 { font-size: 24px; margin-bottom: 12px; color: #2b8a3e; }
        p { color: #4a5568; line-height: 1.5; font-size: 16px; }
    </style>
</head>
<body>
    <div class="card">
        <div class="check">&#10003;</div>
        <h1>Authentication Successful!</h1>
        <p>Infor LN Studio authorization code has been captured.<br><br><b>You can close this tab and return to your terminal.</b></p>
    </div>
</body>
</html>"""

    try:
        tmp_html = Path(tempfile.gettempdir()) / "ln_studio_login_success.html"
        tmp_html.write_text(html_content, encoding="utf-8")
        webbrowser.open(tmp_html.as_uri())
    except Exception:
        pass

    sys.exit(0)


if __name__ == "__main__":
    main()
