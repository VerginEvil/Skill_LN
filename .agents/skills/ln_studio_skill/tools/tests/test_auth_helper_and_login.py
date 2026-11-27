#!/usr/bin/env python3
"""
Unit tests for ln_auth_helper.py, capture_oob.py, and 'login' subcommand.
"""

import sys
import unittest
import urllib.parse
from pathlib import Path
from unittest.mock import patch, MagicMock

_TOOLS_DIR = Path(__file__).resolve().parent.parent
if str(_TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(_TOOLS_DIR))

from ln_env_manager import IonapiConfig, OAuth2TokenManager
from ln_auth_helper import (
    build_robust_auth_url, register_oob_protocol, unregister_oob_protocol,
    get_windows_clipboard_text, get_pending_code_file
)
from ln_component_builder import resolve_ionapi_config


class TestAuthHelperAndLogin(unittest.TestCase):

    def setUp(self):
        self.sample_config = IonapiConfig(
            tenant_id="SLNBGS786BCXMXWQ_TST",
            client_name="LN Studio",
            device_type="11",
            client_id="SLNBGS786BCXMXWQ_TST~L871tflFMmNqtUSvKdCMbXwlmqfTN5tp6Hs7AUlS2JU",
            client_secret="dummy_secret",
            gateway_url="https://mingle-ionapi.ne1.inforcloudsuite.com",
            auth_url="https://mingle-sso.ne1.inforcloudsuite.com/SLNBGS786BCXMXWQ_TST/as/authorization.oauth2",
            token_url="https://mingle-sso.ne1.inforcloudsuite.com/SLNBGS786BCXMXWQ_TST/as/token.oauth2",
            revoke_url="https://mingle-sso.ne1.inforcloudsuite.com/SLNBGS786BCXMXWQ_TST/as/revoke_token.oauth2",
            scope="",
            redirect_uri="oob://localhost/lnstudio",
        )

    def test_build_robust_auth_url_suppresses_empty_scope(self):
        url, state = build_robust_auth_url(self.sample_config)
        self.assertIn("client_id=", url)
        self.assertIn("redirect_uri=oob%3A%2F%2Flocalhost%2Flnstudio", url)
        self.assertIn(f"state={state}", url)
        self.assertNotIn("scope=", url, "Empty or openid scope must be omitted to prevent Federation Hub crash")

    def test_build_robust_auth_url_includes_custom_scope(self):
        self.sample_config.scope = "custom_scope"
        url, state = build_robust_auth_url(self.sample_config)
        self.assertIn("scope=custom_scope", url)

    def test_resolve_ionapi_config_from_knowledge_docs(self):
        try:
            name, cfg = resolve_ionapi_config(workspace_name="SCS_TST")
        except ValueError:
            self.skipTest("Local Studio cloudenv.prefs not available on host")
        self.assertEqual(name, "SCS_TST")
        self.assertEqual(cfg.tenant_id, "SLNBGS786BCXMXWQ_TST")
        self.assertTrue(cfg.client_id.startswith("SLNBGS786BCXMXWQ_TST~"))

    @unittest.skipUnless(sys.platform == "win32", "Windows specific registry test")
    def test_register_and_unregister_oob_protocol(self):
        ok = register_oob_protocol()
        self.assertTrue(ok)
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Classes\oob\shell\open\command") as key:
            cmd = winreg.QueryValue(key, "")
            self.assertIn("capture_oob.py", cmd)

        un_ok = unregister_oob_protocol()
        self.assertTrue(un_ok)
        with self.assertRaises(FileNotFoundError):
            winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Classes\oob")

        # Re-register for live convenience
        register_oob_protocol()

    @unittest.skipUnless(sys.platform == "win32", "Windows specific clipboard test")
    def test_clipboard_reader_safe(self):
        clip = get_windows_clipboard_text()
        self.assertTrue(clip is None or isinstance(clip, str))

    def test_cmd_login_status_flag(self):
        """Asserts login --status checks token validity and prints structured summary without launching browser."""
        import io
        import argparse
        from ln_component_builder import cmd_login

        import tempfile
        import json as _json
        with tempfile.TemporaryDirectory() as td:
            ionapi_p = Path(td) / "demo.ionapi"
            ionapi_p.write_text(
                _json.dumps({
                    "ti": "TEST_TENANT",
                    "cn": "LNStudio",
                    "ci": "TEST_CI",
                    "cs": "TEST_CS",
                    "iu": "https://ionapi.example.com",
                    "pu": "https://sso.example.com/as/",
                    "ot": "token.oauth2",
                    "oa": "authorization.oauth2",
                }),
                encoding="utf-8",
            )
            args = argparse.Namespace(
                workspace="DEMO_ENV",
                env_name=None,
                ionapi=str(ionapi_p),
                status=True,
                check_only=False,
                json=True,
                register_protocol=False,
                unregister_protocol=False,
            )

            with patch("ln_env_manager.OAuth2TokenManager.check_token_status") as mock_chk:
                mock_chk.return_value = {
                    "status": "valid",
                    "expires_in": 1200.0,
                    "has_refresh_token": True,
                    "access_token": "dummy_tok",
                    "refresh_token": "dummy_ref",
                }
                with patch("sys.stdout", new_callable=io.StringIO) as mock_out:
                    cmd_login(args)
                    out = mock_out.getvalue()
                    self.assertIn('"status": "valid"', out)
                    self.assertIn('"expires_in": 1200.0', out)

    def test_pending_code_global_auto_exchange_and_get_valid_token(self):
        """Asserts capture_oob writes .pending_code_global.txt and get_valid_token exchanges it."""
        import tempfile
        import capture_oob
        from ln_auth_helper import save_pending_auth_session, read_pending_code_for_env

        with tempfile.TemporaryDirectory() as td:
            cache_dir = Path(td)
            save_pending_auth_session("DEMO_ENV", "state-123", cache_dir=cache_dir)
            capture_oob.write_captured_code("CODE_XYZ", state="state-123", cache_dir=cache_dir)

            self.assertTrue((cache_dir / ".pending_code_global.txt").is_file())
            self.assertEqual(
                read_pending_code_for_env("DEMO_ENV", expected_state="state-123", cache_dir=cache_dir),
                "CODE_XYZ",
            )
            self.assertIsNone(
                read_pending_code_for_env("DEMO_ENV", expected_state="other-state", cache_dir=cache_dir),
            )

            mgr = OAuth2TokenManager(cache_dir=cache_dir)
            with patch.object(
                mgr,
                "exchange_authorization_code",
                return_value={"access_token": "tok_from_oob", "refresh_token": "ref_1", "expires_in": 3600},
            ):
                tok = mgr.get_valid_token("DEMO_ENV", config=self.sample_config)
            self.assertIsNotNone(tok)
            self.assertEqual(tok["access_token"], "tok_from_oob")
            self.assertIsNotNone(mgr.load_token("DEMO_ENV"))

    def test_acquire_interactive_token_eof_raises_actionable_permission_error(self):
        """Asserts non-TTY EOF raises PermissionError with actionable instructions instead of EOFError."""
        import tempfile

        with tempfile.TemporaryDirectory() as td:
            mgr = OAuth2TokenManager(cache_dir=Path(td))

            def _eof_prompt(_msg):
                raise EOFError()

            with self.assertRaises(PermissionError) as ctx:
                mgr.acquire_interactive_token(
                    env_name="DEMO_ENV",
                    config=self.sample_config,
                    manual_auth=True,
                    input_fn=_eof_prompt,
                )
            self.assertIn("Non-interactive shell", str(ctx.exception))
            self.assertIn("--exchange-pending", str(ctx.exception))


if __name__ == "__main__":
    unittest.main()
