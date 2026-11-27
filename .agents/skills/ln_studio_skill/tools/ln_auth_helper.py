#!/usr/bin/env python3
"""
ln_studio_skill/tools/ln_auth_helper.py
Comprehensive OAuth2 Authentication & Token Acquisition Engine for Infor LN Studio.

Solves the Infor CloudSuite 'oob://localhost/lnstudio' browser protocol mismatch:
1. Multi-Channel Authorization Code Capture:
   - Channel A: Windows 'oob://' Custom URI Scheme Protocol Handler (HKCU registration)
   - Channel B: Zero-dependency Windows Clipboard Auto-Detection (ctypes user32)
   - Channel C: Interactive terminal prompt (accepts URL, raw code, or encoded string)
2. PingFederate / Infor OS Federation Hub Sensitivity Fix:
   - Generates cryptographically secure UUID `state` parameters
   - Suppresses invalid/unconfigured `scope` (e.g. 'openid') that triggers Federation Hub errors
3. Automated Token Exchange & Verification:
   - Exchanges authorization code for Access Token + Refresh Token
   - Automatically synchronizes cloudenv.prefs and workspace connectivity.prefs
   - Pings Infor LN Server via Headless JCA
"""

import os
import sys
import re
import time
import json
import uuid
import ctypes
import tempfile
import threading
import urllib.parse
from pathlib import Path
from typing import Optional, Dict, Any, Tuple

_TOOLS_DIR = Path(__file__).resolve().parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

from ln_env_manager import IonapiConfig, OAuth2TokenManager, extract_auth_code_from_input


# ==============================================================================
# Windows Clipboard Monitoring (Zero External Dependencies)
# ==============================================================================

def get_windows_clipboard_text() -> Optional[str]:
    """Reads current unicode text from Windows clipboard using standard ctypes."""
    if sys.platform != "win32":
        return None

    user32 = ctypes.windll.user32
    kernel32 = ctypes.windll.kernel32

    user32.GetClipboardData.restype = ctypes.c_void_p
    user32.GetClipboardData.argtypes = [ctypes.c_uint]
    kernel32.GlobalLock.restype = ctypes.c_void_p
    kernel32.GlobalLock.argtypes = [ctypes.c_void_p]
    kernel32.GlobalUnlock.argtypes = [ctypes.c_void_p]

    if not user32.OpenClipboard(0):
        return None
    try:
        CF_UNICODETEXT = 13
        handle = user32.GetClipboardData(CF_UNICODETEXT)
        if not handle:
            return None
        pointer = kernel32.GlobalLock(handle)
        if not pointer:
            return None
        text = ctypes.c_wchar_p(pointer).value
        kernel32.GlobalUnlock(handle)
        return text
    except Exception:
        return None
    finally:
        user32.CloseClipboard()


# ==============================================================================
# Windows 'oob://' Custom URI Scheme Protocol Handler
# ==============================================================================

def get_oob_handler_script() -> Path:
    """Returns the path to the standalone oob protocol handler dispatcher script."""
    return _TOOLS_DIR / "capture_oob.py"


def register_oob_protocol() -> bool:
    """
    Registers 'oob://' custom URI scheme under HKEY_CURRENT_USER\\Software\\Classes\\oob.
    Requires ZERO administrator privileges. Allows Chrome/Edge to forward 'oob://localhost/lnstudio?code=...'
    directly into our Python handler.
    """
    if sys.platform != "win32":
        return False

    try:
        import winreg

        handler_py = get_oob_handler_script()
        python_exe = sys.executable

        key_path = r"Software\Classes\oob"
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key_path) as key:
            winreg.SetValueEx(key, "", 0, winreg.REG_SZ, "URL:Infor LN Studio OOB Protocol")
            winreg.SetValueEx(key, "URL Protocol", 0, winreg.REG_SZ, "")

        cmd_key_path = r"Software\Classes\oob\shell\open\command"
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, cmd_key_path) as cmd_key:
            cmd_val = f'"{python_exe}" "{handler_py}" "%1"'
            winreg.SetValueEx(cmd_key, "", 0, winreg.REG_SZ, cmd_val)

        return True
    except Exception as e:
        print(f"[WARN] Failed to register oob:// protocol in registry: {e}", file=sys.stderr)
        return False


def unregister_oob_protocol() -> bool:
    """Unregisters 'oob://' custom URI scheme from HKEY_CURRENT_USER."""
    if sys.platform != "win32":
        return False
    try:
        import winreg
        def delete_key_tree(root, subkey):
            try:
                with winreg.OpenKey(root, subkey, 0, winreg.KEY_ALL_ACCESS) as k:
                    while True:
                        try:
                            child = winreg.EnumKey(k, 0)
                            delete_key_tree(root, f"{subkey}\\{child}")
                        except OSError:
                            break
                winreg.DeleteKey(root, subkey)
            except FileNotFoundError:
                pass

        delete_key_tree(winreg.HKEY_CURRENT_USER, r"Software\Classes\oob")
        return True
    except Exception as e:
        print(f"[WARN] Failed to unregister oob:// protocol: {e}", file=sys.stderr)
        return False


# ==============================================================================
# Multi-Channel Authorization Code Listener
# ==============================================================================

def _safe_env_key(env_name: str) -> str:
    return "".join(c if (c.isalnum() or c in ".-_") else "_" for c in env_name)


def get_token_cache_dir(cache_dir: Optional[Path] = None) -> Path:
    target = cache_dir or (Path.home() / ".ln_studio" / "tokens")
    target.mkdir(parents=True, exist_ok=True)
    return target


def get_pending_code_file(env_name: str, cache_dir: Optional[Path] = None) -> Path:
    """Returns path to the temporary pending auth code file for an environment."""
    return get_token_cache_dir(cache_dir) / f".pending_code_{_safe_env_key(env_name)}.txt"


def get_global_pending_code_file(cache_dir: Optional[Path] = None) -> Path:
    """Returns path to the global pending auth code file written by oob:// handlers."""
    return get_token_cache_dir(cache_dir) / ".pending_code_global.txt"


def get_pending_auth_session_file(env_name: str, cache_dir: Optional[Path] = None) -> Path:
    """Returns path to the pending auth session metadata file (.pending_auth_<env>.json)."""
    return get_token_cache_dir(cache_dir) / f".pending_auth_{_safe_env_key(env_name)}.json"


def save_pending_auth_session(
    env_name: str,
    state: str,
    ionapi_path: Optional[str] = None,
    cache_dir: Optional[Path] = None,
) -> Path:
    """Persists pending OAuth2 SSO session state for two-step non-blocking exchange."""
    sess_file = get_pending_auth_session_file(env_name, cache_dir)
    payload = {
        "workspace": env_name,
        "state": state,
        "ionapi_path": ionapi_path,
        "created_at": time.time(),
    }
    sess_file.write_text(json.dumps(payload, indent=2), encoding="utf-8")
    return sess_file


def _parse_pending_code_payload(path: Path) -> Optional[Tuple[str, Optional[str], float]]:
    if not path.is_file():
        return None
    try:
        raw = path.read_text(encoding="utf-8").strip()
        if not raw:
            return None
        mtime = path.stat().st_mtime
        if raw.startswith("{"):
            data = json.loads(raw)
            code = str(data.get("code") or "").strip()
            state = str(data.get("state") or "").strip() or None
            captured_at = float(data.get("captured_at") or mtime)
        else:
            code = extract_auth_code_from_input(raw)
            state = None
            captured_at = mtime
        if code:
            return code, state, captured_at
    except Exception:
        return None
    return None


def read_pending_code_for_env(
    env_name: str,
    expected_state: Optional[str] = None,
    cache_dir: Optional[Path] = None,
    max_age_seconds: float = 600.0,
) -> Optional[str]:
    """
    Reads a captured authorization code for `env_name` from `.pending_code_<env>.txt`
    or `.pending_code_global.txt`, validating state or freshness (<= max_age_seconds).
    """
    eff_state = expected_state
    sess_file = get_pending_auth_session_file(env_name, cache_dir)
    if not eff_state and sess_file.is_file():
        try:
            sess_data = json.loads(sess_file.read_text(encoding="utf-8"))
            eff_state = str(sess_data.get("state") or "").strip() or None
        except Exception:
            pass

    now = time.time()
    candidates = [
        get_pending_code_file(env_name, cache_dir),
        get_global_pending_code_file(cache_dir),
    ]
    for cand in candidates:
        parsed = _parse_pending_code_payload(cand)
        if not parsed:
            continue
        code, code_state, captured_at = parsed
        if eff_state and code_state:
            if code_state == eff_state:
                return code
            continue
        if (now - captured_at) <= max_age_seconds:
            return code
    return None


def clear_pending_auth_files(env_name: str, cache_dir: Optional[Path] = None) -> None:
    """Removes consumed pending OAuth2 code and session metadata files."""
    for p in (
        get_pending_code_file(env_name, cache_dir),
        get_global_pending_code_file(cache_dir),
        get_pending_auth_session_file(env_name, cache_dir),
    ):
        try:
            p.unlink(missing_ok=True)
        except Exception:
            pass


def exchange_pending_code(
    env_name: str,
    config: IonapiConfig,
    token_manager: Optional[OAuth2TokenManager] = None,
    expected_state: Optional[str] = None,
    cache_dir: Optional[Path] = None,
) -> Optional[Dict[str, Any]]:
    """Exchanges a captured pending OOB code into `<env>.json` if one matches `env_name`."""
    mgr = token_manager or OAuth2TokenManager(cache_dir=cache_dir)
    code = read_pending_code_for_env(env_name, expected_state=expected_state, cache_dir=mgr.cache_dir)
    if not code:
        return None
    token_resp = mgr.exchange_authorization_code(
        config=config,
        code=code,
        redirect_uri=config.redirect_uri or "oob://localhost/lnstudio",
    )
    if "expires_at" not in token_resp and "expires_in" in token_resp:
        token_resp["expires_at"] = time.time() + float(token_resp["expires_in"])
    mgr.save_token(env_name, token_resp)
    clear_pending_auth_files(env_name, cache_dir=mgr.cache_dir)
    return token_resp


def build_robust_auth_url(config: IonapiConfig, state: Optional[str] = None) -> Tuple[str, str]:
    """
    Builds authorization URL with strict compliance for Infor PingFederate:
    1. Generates a UUID `state` parameter to prevent Federation Hub errors.
    2. Only includes `scope` if explicitly configured and non-empty.
    """
    eff_state = state or str(uuid.uuid4())
    params = {
        "client_id": config.client_id,
        "response_type": "code",
        "redirect_uri": config.redirect_uri or "oob://localhost/lnstudio",
        "state": eff_state,
    }
    if config.scope and config.scope.strip() and config.scope.strip() != "openid":
        params["scope"] = config.scope.strip()

    sep = "&" if "?" in config.auth_url else "?"
    url = f"{config.auth_url}{sep}{urllib.parse.urlencode(params)}"
    return url, eff_state


def listen_and_capture_auth_code(
    env_name: str,
    auth_url: str,
    expected_state: str,
    timeout: float = 180.0,
    no_browser: bool = False,
) -> str:
    """
    Captures authorization code using 3 concurrent channels:
    Channel 1: Windows Protocol Handler ('oob://') file signal (.pending_code_<env>.txt & .pending_code_global.txt)
    Channel 2: Windows Clipboard Auto-Detection
    Channel 3: Terminal manual prompt (skipped automatically in non-TTY shells)
    """
    save_pending_auth_session(env_name=env_name, state=expected_state)
    pending_file = get_pending_code_file(env_name)
    global_file = get_global_pending_code_file()
    for stale in (pending_file, global_file):
        if stale.exists():
            try:
                stale.unlink()
            except Exception:
                pass

    # Ensure Windows oob:// protocol handler is registered
    if sys.platform == "win32":
        register_oob_protocol()

    captured_code_box = [None]
    stop_event = threading.Event()

    # Channel 3: Background terminal prompt thread (only when interactive TTY)
    def terminal_input_worker():
        try:
            val = input("\n[Option C] Or paste redirected URL / code here: ").strip()
            if val and not captured_code_box[0]:
                code = extract_auth_code_from_input(val)
                if code:
                    captured_code_box[0] = code
                    stop_event.set()
        except (EOFError, KeyboardInterrupt):
            pass

    # Channel 2: Clipboard monitoring thread
    initial_clip = get_windows_clipboard_text()
    def clipboard_worker():
        nonlocal initial_clip
        while not stop_event.is_set():
            time.sleep(0.4)
            clip = get_windows_clipboard_text()
            if clip and clip != initial_clip:
                initial_clip = clip
                if "oob://localhost/lnstudio" in clip or "code=" in clip:
                    code = extract_auth_code_from_input(clip)
                    if code and len(code) >= 10:
                        print(f"\n[AUTO-DETECT] Detected authorization URL in Clipboard!")
                        captured_code_box[0] = code
                        stop_event.set()
                        return

    if sys.platform == "win32":
        clip_thread = threading.Thread(target=clipboard_worker, daemon=True)
        clip_thread.start()

    if sys.stdin is not None and hasattr(sys.stdin, "isatty") and sys.stdin.isatty():
        prompt_thread = threading.Thread(target=terminal_input_worker, daemon=True)
        prompt_thread.start()

    # Banner explanation
    print("=" * 80)
    print(f"  Infor CloudSuite SSO Login for '{env_name}'")
    print("=" * 80)
    print(f"Authorization URL:\n  {auth_url}\n")
    print("How to complete login:")
    print("  1. Open the Authorization URL in your browser, sign in, and click 'Allow'.")
    print("  2. When prompted to open the 'oob://' protocol handler, click 'Open'.")
    print("  3. Or run 'skill-ln login --exchange-pending --workspace " + env_name + "' after SSO.")
    print("=" * 80)

    if not no_browser:
        try:
            import webbrowser
            webbrowser.open(auth_url)
        except Exception:
            pass

    # Channel 1: Main thread polls per-env and global protocol signal files
    start_time = time.time()
    while time.time() - start_time < timeout:
        if stop_event.is_set() and captured_code_box[0]:
            break

        code = read_pending_code_for_env(env_name, expected_state=expected_state)
        if code:
            print(f"\n[AUTO-DETECT] Captured via Windows 'oob://' Protocol Handler!")
            captured_code_box[0] = code
            stop_event.set()
            break

        time.sleep(0.3)

    stop_event.set()
    if not captured_code_box[0]:
        raise TimeoutError(
            f"OAuth2 login timed out after {timeout}s without receiving authorization code. "
            f"After completing browser SSO, run 'skill-ln login --status --workspace {env_name}' "
            f"or 'skill-ln login --exchange-pending --workspace {env_name}'."
        )

    return captured_code_box[0]


# ==============================================================================
# High-Level Login Orchestrator
# ==============================================================================

def execute_login(
    env_name: str,
    config: IonapiConfig,
    workspace_name: Optional[str] = None,
    ping_after: bool = True,
    timeout: float = 180.0,
    no_browser: bool = False,
    wait: Optional[bool] = None,
    code: Optional[str] = None,
    redirect_url: Optional[str] = None,
    exchange_pending: bool = False,
) -> Dict[str, Any]:
    """
    Executes a clean, self-contained OAuth2 login flow supporting:
    - Direct `--code` / `--redirect-url` exchange
    - `--exchange-pending` from `oob://` signal files
    - Two-step non-blocking mode when running in a non-TTY shell without `--wait`
    - Blocking multi-channel auto-capture when TTY or `--wait` is active
    """
    token_mgr = OAuth2TokenManager()
    resolved_code: Optional[str] = None

    if code:
        resolved_code = extract_auth_code_from_input(code)
    elif redirect_url:
        resolved_code = extract_auth_code_from_input(redirect_url)
    elif exchange_pending:
        exchanged = exchange_pending_code(env_name, config, token_manager=token_mgr)
        if not exchanged:
            raise ValueError(
                f"No matching pending OOB authorization code found for '{env_name}'. "
                f"Start SSO first or pass --code / --redirect-url."
            )
        token_resp = exchanged
        resolved_code = "__EXCHANGED__"

    if resolved_code is None:
        # Try any fresh pending code first before starting a new SSO flow
        exchanged = exchange_pending_code(env_name, config, token_manager=token_mgr)
        if exchanged:
            token_resp = exchanged
            resolved_code = "__EXCHANGED__"

    if resolved_code is None:
        auth_url, state = build_robust_auth_url(config)
        is_tty = bool(sys.stdin is not None and hasattr(sys.stdin, "isatty") and sys.stdin.isatty())
        should_wait = is_tty if wait is None else bool(wait)

        if not should_wait:
            save_pending_auth_session(env_name=env_name, state=state)
            if sys.platform == "win32":
                register_oob_protocol()
            if not no_browser:
                try:
                    import webbrowser
                    webbrowser.open(auth_url)
                except Exception:
                    pass
            print("=" * 80)
            print(f"  Infor CloudSuite SSO Login Initiated for '{env_name}' (Two-Step Mode)")
            print("=" * 80)
            print(f"Authorization URL:\n  {auth_url}\n")
            print("Next step after completing browser SSO:")
            print(f"  skill-ln login --status --workspace {workspace_name or env_name}")
            print(f"  # or: skill-ln login --exchange-pending --workspace {workspace_name or env_name}")
            print("=" * 80)
            return {"status": "pending_sso", "workspace": env_name, "auth_url": auth_url, "state": state}

        resolved_code = listen_and_capture_auth_code(
            env_name=env_name,
            auth_url=auth_url,
            expected_state=state,
            timeout=timeout,
            no_browser=no_browser,
        )

    if resolved_code != "__EXCHANGED__":
        print(f"\n[OK] Exchanging authorization code for OAuth2 tokens...")
        token_resp = token_mgr.exchange_authorization_code(
            config=config,
            code=resolved_code,
            redirect_uri=config.redirect_uri or "oob://localhost/lnstudio",
        )
        token_mgr.save_token(env_name, token_resp)
        clear_pending_auth_files(env_name, cache_dir=token_mgr.cache_dir)

    print(f"[SUCCESS] OAuth2 Access Token & Refresh Token saved for '{env_name}'")

    # Synchronize workspace connectivity if provided
    from ln_workspace_manager import get_workspace_root
    from ln_env_manager import sync_cloudenv_prefs, sync_connectivity_prefs

    from ln_workspace_manager import get_studio_installation_path
    studio_path = get_studio_installation_path()
    cloudenv_prefs = studio_path / "configuration" / ".settings" / "com.infor.erpln.jca.connectivity.cloudenv.prefs"
    sync_cloudenv_prefs(cloudenv_prefs, env_name, config)

    ws_root = get_workspace_root()
    ws = workspace_name or env_name
    if ws_root and (ws_root / ws).exists():
        ws_path = ws_root / ws
        conn_prefs = ws_path / ".metadata" / ".plugins" / "org.eclipse.core.runtime" / ".settings" / "com.infor.erpln.jca.connectivity.prefs"
        sync_connectivity_prefs(conn_prefs, env_name, config)
        print(f"[OK] Synchronized workspace connectivity.prefs in '{ws_path}'")

    if ping_after:
        from ln_server_client import HeadlessJavaJcaTransport, LNStudioServerClient
        print(f"[...] Pinging Infor LN Server for '{env_name}'...")
        transport = HeadlessJavaJcaTransport(
            gateway_url=config.gateway_url,
            tenant_id=config.tenant_id,
            access_token=token_resp["access_token"],
            studio_path=studio_path,
        )
        client = LNStudioServerClient(transport=transport)
        if client.ping():
            print(f"[SUCCESS] Live JCA Ping verified for '{env_name}'! Connection is fully ready.")
        else:
            print(f"[WARN] JCA Ping returned false.", file=sys.stderr)

    return token_resp
