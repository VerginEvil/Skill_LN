#!/usr/bin/env python3
"""
Unit Test Suite for Standalone 4GL & DAL Audit Engine (`scripts/audit_4gl.py`).
Covers Task 1:
- 1.1 Table Declaration Enforcement (TBL001)
- 1.2 Data Dictionary Schema Cache & Field/Domain Verification (TBL002 & DMN001) + --auto-fetch-dd
- 1.3 Lightweight Recursive Descent AST Parser (SYN001 & Call-Graph CAV003)
- Existing DAL/Cloud/Include/Caveat rules (DAL001-004, CLD001-002, INC001, CAV001)
"""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

# Add scripts directory to path
SKILL_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SKILL_ROOT / "scripts"))

from audit_4gl import Auditor4GL, DataDictionaryCache


class TestAudit4GL(unittest.TestCase):
    def setUp(self):
        self.auditor = Auditor4GL(skill_dir=SKILL_ROOT, cloud_mode=False)
        self.cloud_auditor = Auditor4GL(skill_dir=SKILL_ROOT, cloud_mode=True)

    def test_valid_dal2_script(self):
        """Asserts 0 errors and 0 warnings on fully compliant DAL2 script."""
        script = """
#include <bic_dal>

function extern long before.save.object(long mode)
{
    if mode == DAL_NEW then
        dal.set.error.message("tcgen0001")
        return(DALHOOKERROR)
    endif
    return(0)
}

function extern void item.update(long i.mode)
{
}

function extern long item.check(long has_changed)
{
    return(0)
}
"""
        diags = self.auditor.audit_content(script, "tccom001.dal", mode="dal2")
        errors = [d for d in diags if d.severity == "ERROR"]
        warnings = [d for d in diags if d.severity == "WARNING"]
        self.assertEqual(len(errors), 0, f"Expected 0 errors, got: {[str(e) for e in errors]}")
        self.assertEqual(len(warnings), 0, f"Expected 0 warnings, got: {[str(w) for w in warnings]}")

    def test_dal_interactive_dialog_rejection(self):
        """Asserts DAL001 triggered when message() or ask.enum() is present in DAL2 script."""
        script = """
function extern long before.save.object(long mode)
{
    message("Validation failed")
    ask.enum("Do you want to proceed?", 1)
    return(0)
}
"""
        diags = self.auditor.audit_content(script, "tccom001.dal", mode="dal2")
        dal001_diags = [d for d in diags if d.code == "DAL001"]
        self.assertGreaterEqual(len(dal001_diags), 2)
        self.assertTrue(all("prohibited in DAL scripts" in d.message for d in dal001_diags))

    def test_dal_hook_signature_validation(self):
        """Asserts DAL002 triggered when .update lacks 'long i.mode' or .check lacks 'long has_changed'."""
        script = """
function extern void item.update()
{
}

function extern long item.check()
{
    return(0)
}
"""
        diags = self.auditor.audit_content(script, "tccom001.dal", mode="dal2")
        dal002_diags = [d for d in diags if d.code == "DAL002"]
        self.assertEqual(len(dal002_diags), 2)
        self.assertTrue(any("long i.mode" in d.message for d in dal002_diags))
        self.assertTrue(any("long has_changed" in d.message for d in dal002_diags))

    def test_cloud_untrusted_function(self):
        """Asserts CLD001 triggered in --cloud mode on untrusted function call."""
        script = """
#include <bic_cmf>

function void send_legacy_mail()
{
    cmf.create()
}
"""
        diags_regular = self.auditor.audit_content(script, "myscript.cln", mode="general")
        self.assertFalse(any(d.code == "CLD001" for d in diags_regular))

        diags_cloud = self.cloud_auditor.audit_content(script, "myscript.cln", mode="general")
        cld001_diags = [d for d in diags_cloud if d.code == "CLD001"]
        self.assertGreaterEqual(len(cld001_diags), 1)
        self.assertTrue(any("untrusted" in d.message.lower() for d in cld001_diags))

    def test_missing_include_header(self):
        """Asserts INC001 triggered when calling Json function without #include <bic_json>."""
        script_missing = """
function void process_json()
{
    Json.getString(0, "status")
}
"""
        diags_missing = self.auditor.audit_content(script_missing, "myscript.cln", mode="general")
        inc001_diags = [d for d in diags_missing if d.code == "INC001"]
        self.assertGreaterEqual(len(inc001_diags), 1)
        self.assertTrue(any("bic_json" in d.message for d in inc001_diags))

        script_with_include = """
#include <bic_json>

function void process_json()
{
    Json.getString(0, "status")
}
"""
        diags_with = self.auditor.audit_content(script_with_include, "myscript.cln", mode="general")
        self.assertFalse(any(d.code == "INC001" for d in diags_with))

    def test_anti_pattern_double_equality(self):
        """Asserts CAV001 triggered on direct float equality 'val == 100.0'."""
        script = """
function void calculate(double amount)
{
    if amount == 100.0 then
    endif
}
"""
        diags = self.auditor.audit_content(script, "myscript.cln", mode="general")
        cav001_diags = [d for d in diags if d.code == "CAV001"]
        self.assertGreaterEqual(len(cav001_diags), 1)
        self.assertTrue(any("floating-point" in d.message.lower() for d in cav001_diags))

    def test_unbalanced_block_detection(self):
        """Asserts SYN001 triggered on unclosed select or if statements."""
        script_unclosed_select = """
declaration:
    table ttcibd001

function void query_data()
{
    select tcibd001.*
    from tcibd001
    selectdo
        | missing endselect
}
"""
        diags = self.auditor.audit_content(script_unclosed_select, "myscript.cln", mode="general")
        syn001_diags = [d for d in diags if d.code == "SYN001"]
        self.assertGreaterEqual(len(syn001_diags), 1)
        self.assertTrue(any("select" in d.message.lower() for d in syn001_diags))

        script_unclosed_if = """
function void check_cond(long flag)
{
    if flag then
        | missing endif
}
"""
        diags_if = self.auditor.audit_content(script_unclosed_if, "myscript.cln", mode="general")
        syn001_if = [d for d in diags_if if d.code == "SYN001"]
        self.assertGreaterEqual(len(syn001_if), 1)
        self.assertTrue(any("if" in d.message.lower() for d in syn001_if))

    # =========================================================================
    # Task 1.1: Table Declaration Enforcement (Rule TBL001)
    # =========================================================================
    def test_tbl001_undeclared_table_flagged_and_main_table_exempted(self):
        """Asserts TBL001 flags referenced tables missing 'table t<name>' while exempting main_table."""
        script = """
declaration:
    table ttcibd001

function extern long before.save.object(long mode)
{
    | tdsls400 is the main table of tdsls400.dal (exempted)
    if isspace(tdsls400.orno) then
        return(DALHOOKERROR)
    endif

    | tcibd001 is declared in declaration: (valid)
    select tcibd001.item
    from tcibd001
    where tcibd001._index1 = {:tdsls401.item}
    selectdo
    endselect

    return(0)
}
"""
        # tdsls400 is inferred from filename tdsls400.dal; tcibd001 is declared; tdsls401 is undeclared!
        diags = self.auditor.audit_content(script, "tdsls400.dal", mode="dal2")
        tbl001_diags = [d for d in diags if d.code == "TBL001"]
        self.assertEqual(len(tbl001_diags), 1)
        self.assertIn("tdsls401", tbl001_diags[0].message)
        self.assertIn("table ttdsls401", tbl001_diags[0].fix_suggestion)

        # Now test explicit --main-table exemption
        diags_explicit = self.auditor.audit_content(
            script, "custom_script.cln", mode="general", main_table="tdsls400"
        )
        tbl001_explicit = [d for d in diags_explicit if d.code == "TBL001"]
        self.assertEqual(len(tbl001_explicit), 1)
        self.assertIn("tdsls401", tbl001_explicit[0].message)

    # =========================================================================
    # Task 1.2: Data Dictionary Cache & Field/Domain Verification (TBL002 & DMN001)
    # =========================================================================
    def test_tbl002_and_dmn001_dd_cache_validation_and_auto_fetch(self):
        """Asserts TBL002 and DMN001 validate fields and domains against .ln_dd_cache.json and support auto-fetch."""
        with tempfile.TemporaryDirectory() as tmpdir:
            cache_path = Path(tmpdir) / ".ln_dd_cache.json"
            dd_cache = DataDictionaryCache(cache_path=cache_path)
            dd_cache.update_table(
                "tdsls400",
                fields={
                    "orno": {"domain": "tcorno", "type": "string"},
                    "ofbp": {"domain": "tccom.bpid", "type": "string"},
                },
                indices={"1": ["orno"]},
            )
            dd_cache.update_domain("tcorno", datatype="string", length=9)
            dd_cache.save()

            auditor_with_dd = Auditor4GL(
                skill_dir=SKILL_ROOT,
                dd_cache=DataDictionaryCache(cache_path=cache_path),
            )

            script = """
declaration:
    table ttdsls400
    domain tcorno valid.orno
    domain tcfake.dmn bad.var

function void check_order()
{
    valid.orno = tdsls400.orno
    if isspace(tdsls400.hallucinated_field) then
    endif
}
"""
            diags = auditor_with_dd.audit_content(script, "test.cln", mode="general")
            tbl002 = [d for d in diags if d.code == "TBL002"]
            dmn001 = [d for d in diags if d.code == "DMN001"]

            # _index1 or valid fields ('orno') must NOT trigger TBL002; 'hallucinated_field' MUST trigger TBL002
            self.assertEqual(len(tbl002), 1)
            self.assertIn("tdsls400.hallucinated_field", tbl002[0].message)

            # 'tcorno' is in cache; 'tcfake.dmn' is NOT in cache -> triggers DMN001
            self.assertEqual(len(dmn001), 1)
            self.assertIn("tcfake.dmn", dmn001[0].message)

            # Test --auto-fetch-dd callback resolves missing domain/table dynamically
            fetched_items = []

            def mock_auto_fetch(comp_type: str, comp_name: str):
                fetched_items.append((comp_type, comp_name))
                if comp_type == "domain" and comp_name == "tcfake.dmn":
                    return '<DR_Domain name="tcfake.dmn"><nativeDatatype>6</nativeDatatype></DR_Domain>'
                return None

            auditor_autofetch = Auditor4GL(
                skill_dir=SKILL_ROOT,
                dd_cache=DataDictionaryCache(cache_path=cache_path),
                auto_fetch_dd=True,
                auto_fetch_callback=mock_auto_fetch,
            )
            diags_after = auditor_autofetch.audit_content(script, "test.cln", mode="general")
            self.assertIn(("domain", "tcfake.dmn"), fetched_items)
            dmn001_after = [d for d in diags_after if d.code == "DMN001"]
            self.assertEqual(len(dmn001_after), 0)

    # =========================================================================
    # Task 1.3: AST Parser (Macros, Multi-line SQL, Subqueries & Call-Graph CAV003)
    # =========================================================================
    def test_ast_parser_handles_define_macros_and_sql_subqueries(self):
        """Asserts AST parser handles #define macros, SQL subqueries (select ...), and 'for update'."""
        script = """
declaration:
    table ttdsls400
    table ttdsls401

#define OPEN_IF_VALID(x) \\
    if (x) > 0 then \\
        x = x + 1 \\
    endif

function void complex_query()
{
    long cnt
    cnt = 1
    OPEN_IF_VALID(cnt)

    select tdsls400.*
    from tdsls400 for update
    where tdsls400._index1 = {"SO0001"}
    and exists (
        select tdsls401.orno
        from tdsls401
        where tdsls401.orno = tdsls400.orno
    )
    selectdo
        for cnt = 1 to 5
        endfor
    selectempty
    selecteos
    endselect
}
"""
        diags = self.auditor.audit_content(script, "complex.cln", mode="general")
        syn001 = [d for d in diags if d.code == "SYN001"]
        self.assertEqual(len(syn001), 0, f"Expected 0 SYN001 errors, got: {[str(d) for d in syn001]}")

    def test_ast_call_graph_detects_direct_and_transitive_nested_transactions_cav003(self):
        """Asserts intra-file Call Graph catches helper functions with commit.transaction() called inside active tx."""
        script = """
declaration:
    table ttdsls400

function void deep_helper_commit()
{
    commit.transaction()
}

function void middle_helper()
{
    deep_helper_commit()
}

function void outer_batch_process()
{
    db.retry.point()
    select tdsls400.*
    from tdsls400 for update
    selectdo
        db.update(ttdsls400, db.retry)
        middle_helper()
    selectempty
    endselect
    commit.transaction()
}
"""
        diags = self.auditor.audit_content(script, "batch.cln", mode="general")
        cav003 = [d for d in diags if d.code == "CAV003"]
        self.assertGreaterEqual(len(cav003), 1)
        self.assertTrue(any("middle_helper" in d.message for d in cav003))

    def test_json_output_format(self):
        """Asserts schema compliance of CLI execution with --format json."""
        cli_script = SKILL_ROOT / "scripts" / "audit_4gl.py"
        test_file = SKILL_ROOT / "templates" / "DalTwo.dal"

        proc = subprocess.run(
            [sys.executable, str(cli_script), str(test_file), "--format", "json"],
            capture_output=True,
            text=True,
            encoding="utf-8",
        )
        self.assertEqual(proc.returncode, 0)
        data = json.loads(proc.stdout)
        self.assertIn("summary", data)
        self.assertIn("diagnostics", data)
        self.assertEqual(data["summary"]["status"], "PASSED")
        self.assertIsInstance(data["diagnostics"], list)


    # =========================================================================
    # Task: Extension Modeler Hardening (DAL002, DAL003, EXT001, EXT002)
    # =========================================================================
    def test_dal002_command_hook_return_types(self):
        """Asserts DAL002 enforces boolean for .is.enabled/.is.visible and void/long for before/after command."""
        # Invalid before.command returning boolean
        script_invalid_before = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.approve.before.command"
function extern boolean function.approve.before.command()
{
    return(true)
}
#context_off
"""
        diags = self.auditor.audit_content(script_invalid_before, "whinh4131m000.cln")
        dal002_diags = [d for d in diags if d.code == "DAL002"]
        self.assertGreaterEqual(len(dal002_diags), 1)
        self.assertTrue(any("must return 'void' or 'long'" in d.message for d in dal002_diags))

        # Valid before.command returning void
        script_valid_before = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.approve.before.command"
function extern void function.approve.before.command()
{
}
#context_off
"""
        diags_valid = self.auditor.audit_content(script_valid_before, "whinh4131m000.cln")
        dal002_valid = [d for d in diags_valid if d.code == "DAL002"]
        self.assertEqual(len(dal002_valid), 0)

        # Valid is.enabled returning boolean
        script_valid_enabled = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.approve.is.enabled"
function extern boolean function.approve.is.enabled()
{
    return(true)
}
#context_off
"""
        diags_enabled = self.auditor.audit_content(script_valid_enabled, "whinh4131m000.cln")
        dal002_enabled = [d for d in diags_enabled if d.code == "DAL002"]
        self.assertEqual(len(dal002_enabled), 0)

    def test_dal003_void_function_return_expression_rejected(self):
        """Asserts DAL003 triggers when a void function or before.command contains return(value)."""
        script_return_val = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.approve.before.command"
function extern void function.approve.before.command()
{
    return(true)
}
#context_off
"""
        diags = self.auditor.audit_content(script_return_val, "whinh4131m000.cln")
        dal003_diags = [d for d in diags if d.code == "DAL003"]
        self.assertGreaterEqual(len(dal003_diags), 1)
        self.assertTrue(any("Return value 'true' inside void function/hook" in d.message for d in dal003_diags))

        # Bare return or return() is valid
        script_bare_return = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.approve.before.command"
function extern void function.approve.before.command()
{
    return
}
#context_off
"""
        diags_bare = self.auditor.audit_content(script_bare_return, "whinh4131m000.cln")
        dal003_bare = [d for d in diags_bare if d.code == "DAL003"]
        self.assertEqual(len(dal003_bare), 0)

    def test_session_extension_archetype_detection_and_tx_control(self):
        """Asserts Session Extension (whinh4131m000.cln) with bic_dal2 is classified as 'general' and permits transactions."""
        script = """
#context_on "declarations"
#include <bic_sessionext>
#include <bic_dam>
#include <bic_dal2>
#context_off

#context_on "function.update.status.before.command"
function extern void function.update.status.before.command()
{
    db.retry.point()
    dal.change.object("whinh435")
    dal.set.field("whinh435.stat", 5)
    dal.save.object("whinh435")
    commit.transaction()
}
#context_off
"""
        mode = self.auditor.detect_archetype("whinh4131m000.cln", script)
        self.assertEqual(mode, "general")

        diags = self.auditor.audit_content(script, "whinh4131m000.cln")
        dal005_diags = [d for d in diags if d.code == "DAL005"]
        self.assertEqual(len(dal005_diags), 0, f"Session Extension must not trigger DAL005: {[str(d) for d in dal005_diags]}")

    def test_ext001_declarations_include_boundary(self):
        """Asserts EXT001 flags direct #include outside declarations and missing include for dal.* calls."""
        # Include outside declarations
        script_outside = """
#include <bic_dam>
#context_on "declarations"
#include <bic_sessionext>
#context_off
"""
        diags_outside = self.auditor.audit_content(script_outside, "whinh4131m000.cln")
        ext001_outside = [d for d in diags_outside if d.code == "EXT001" and "outside" in d.message]
        self.assertGreaterEqual(len(ext001_outside), 1)

        # Missing include <bic_dam> for dal.* operations
        script_missing_dal = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "function.run.before.command"
function extern void function.run.before.command()
{
    dal.change.object("whinh435")
}
#context_off
"""
        diags_missing = self.auditor.audit_content(script_missing_dal, "whinh4131m000.cln")
        ext001_missing = [d for d in diags_missing if d.code == "EXT001" and "Missing '#include <bic_dam>'" in d.message]
        self.assertGreaterEqual(len(ext001_missing), 1)

        # Fully compliant script with <bic_dam> inside declarations
        script_ok = """
#context_on "declarations"
#include <bic_sessionext>
#include <bic_dam>
#context_off
#context_on "function.run.before.command"
function extern void function.run.before.command()
{
    dal.change.object("whinh435")
}
#context_off
"""
        diags_ok = self.auditor.audit_content(script_ok, "whinh4131m000.cln")
        ext001_ok = [d for d in diags_ok if d.code == "EXT001"]
        self.assertEqual(len(ext001_ok), 0)

    def test_ext002_hook_scope_mismatch(self):
        """Asserts EXT002 flags Form Command hooks in Table Extensions and DAL hooks in Session Extensions."""
        # Form command hook in Table Extension (whinh431.cln)
        script_tbl_with_cmd = """
#context_on "declarations"
table twhinh431
#include <bic_dal2>
#include <bic_tableext>
#context_off
#context_on "function.approve.before.command"
function extern void function.approve.before.command()
{
}
#context_off
"""
        diags_tbl = self.auditor.audit_content(script_tbl_with_cmd, "whinh431.cln")
        ext002_tbl = [d for d in diags_tbl if d.code == "EXT002"]
        self.assertGreaterEqual(len(ext002_tbl), 1)
        self.assertTrue(any("Form Command hook" in d.message for d in ext002_tbl))

        # Table DAL hook in Session Extension (whinh4131m000.cln)
        script_ses_with_dal = """
#context_on "declarations"
#include <bic_sessionext>
#context_off
#context_on "before.save.object"
function extern long before.save.object(long mode)
{
    return(0)
}
#context_off
"""
        diags_ses = self.auditor.audit_content(script_ses_with_dal, "whinh4131m000.cln")
        ext002_ses = [d for d in diags_ses if d.code == "EXT002"]
        self.assertGreaterEqual(len(ext002_ses), 1)
        self.assertTrue(any("Table DAL hook" in d.message for d in ext002_ses))

    def test_ext001_standard_generated_declarations_includes_permitted(self):
        """Asserts EXT001 permits standard includes under | Additional generated declarations."""
        script_std = """
|*******************************************************************************
|* Extension Script for Table tdsls400
|*******************************************************************************

| Hook declarations
#context_on "declarations"
#context_off

| Additional generated declarations
table   ttdsls400
#include <bic_dal2>
#include <bic_tableext>

| Hook before.save.object
#context_on "before.save.object"
function extern long before.save.object(long mode)
{
    dal.change.object("tdsls400")
    return(0)
}
#context_off

function extern long get.extension.point.version()
{
    return(3)
}
"""
        diags = self.auditor.audit_content(script_std, "txesttdsls400_ext.4gl")
        ext001_errors = [d for d in diags if d.code == "EXT001"]
        self.assertEqual(len(ext001_errors), 0, f"Expected 0 EXT001 errors, got: {ext001_errors}")

    def test_ext001_custom_include_outside_declarations_fails(self):
        """Asserts EXT001 flags custom includes outside #context_on declarations."""
        script_custom_inc = """
| Additional generated declarations
table   ttdsls400
#include <bic_dal2>
#include <otxslidll001>

#context_on "declarations"
#context_off

function extern long get.extension.point.version()
{
    return(3)
}
"""
        diags = self.auditor.audit_content(script_custom_inc, "txesttdsls400_ext.4gl")
        ext001_errors = [d for d in diags if d.code == "EXT001" and "otxslidll001" in d.message]
        self.assertGreaterEqual(len(ext001_errors), 1)

    def test_ext003_standard_framework_function_outside_context_protection(self):
        """Asserts EXT003 enforces anti-tamper protection for standard framework functions."""
        # 3a. Custom function outside context triggers EXT003
        script_custom_fn = """
#context_on "declarations"
#include <bic_sessionext>
#context_off

function extern void my_unwrapped_helper()
{
}
"""
        diags_custom = self.auditor.audit_content(script_custom_fn, "whinh4131m000.cln")
        ext003_custom = [d for d in diags_custom if d.code == "EXT003" and "my_unwrapped_helper" in d.message]
        self.assertGreaterEqual(len(ext003_custom), 1)

        # 3b. Standard framework function improperly wrapped inside context triggers EXT003
        script_wrapped = """
#context_on "functions"
function extern long get.extension.point.version()
{
    return(3)
}
#context_off
"""
        diags_wrapped = self.auditor.audit_content(script_wrapped, "txesttdsls400_ext.4gl")
        ext003_wrapped = [d for d in diags_wrapped if d.code == "EXT003" and "get.extension.point.version" in d.message]
        self.assertGreaterEqual(len(ext003_wrapped), 1)

        # 3c. Standard framework function with modified return type triggers EXT003
        script_bad_sig = """
#context_on "declarations"
table ttdsls400
#context_off

function extern void get.extension.point.version()
{
}
"""
        diags_bad_sig = self.auditor.audit_content(script_bad_sig, "txesttdsls400_ext.4gl")
        ext003_sig = [d for d in diags_bad_sig if d.code == "EXT003" and "get.extension.point.version" in d.message]
        self.assertGreaterEqual(len(ext003_sig), 1)

        # 3d. Removed/missing get.extension.point.version when | Additional generated declarations present triggers EXT003
        script_missing = """
| Additional generated declarations
table   ttdsls400
#include <bic_dal2>
#include <bic_tableext>

#context_on "before.save.object"
function extern long before.save.object(long mode)
{
    return(0)
}
#context_off
"""
        diags_missing = self.auditor.audit_content(script_missing, "txesttdsls400_ext.4gl")
        ext003_missing = [d for d in diags_missing if d.code == "EXT003" and "missing or was removed" in d.message]
        self.assertGreaterEqual(len(ext003_missing), 1)

    def test_ext003_context_balance_and_declaration_boundaries(self):
        """Asserts EXT003 checks unclosed context blocks, unmatched context_off, and custom declarations."""
        # Unclosed context
        script_unclosed = """
#context_on "declarations"
table ttdsls400
"""
        diags_unclosed = self.auditor.audit_content(script_unclosed, "txesttdsls400_ext.4gl")
        ext003_unclosed = [d for d in diags_unclosed if d.code == "EXT003" and "Unclosed" in d.message]
        self.assertGreaterEqual(len(ext003_unclosed), 1)

        # Unmatched context_off
        script_unmatched = """
#context_off
"""
        diags_unmatched = self.auditor.audit_content(script_unmatched, "txesttdsls400_ext.4gl")
        ext003_unmatched = [d for d in diags_unmatched if d.code == "EXT003" and "Unmatched '#context_off'" in d.message]
        self.assertGreaterEqual(len(ext003_unmatched), 1)

        # Custom declaration outside context
        script_custom_decl = """
long my_custom_var

#context_on "declarations"
table ttdsls400
#context_off
"""
        diags_decl = self.auditor.audit_content(script_custom_decl, "txesttdsls400_ext.4gl")
        ext003_decl = [d for d in diags_decl if d.code == "EXT003" and "Custom declaration" in d.message]
        self.assertGreaterEqual(len(ext003_decl), 1)


    def test_dmn002_utc_assigned_to_date_field(self):
        """Asserts DMN002 flags assigning date.to.utc() or utc.num() to Date fields."""
        script = """
table ttxcmg010

function void set_dates()
{
    txcmg010.docd = date.to.utc(2026, 11, 6, 0, 0, 0)
    txcmg010.dued = utc.num()
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln")
        dmn002_diags = [d for d in diags if d.code == "DMN002"]
        self.assertEqual(len(dmn002_diags), 2)
        self.assertTrue(all(d.severity == "ERROR" for d in dmn002_diags))
        self.assertTrue(any("date.to.utc" in d.message for d in dmn002_diags))
        self.assertTrue(any("utc.num" in d.message for d in dmn002_diags))

    def test_dmn002_valid_date_assignment(self):
        """Asserts DMN002 does NOT trigger for date.num() or Julian day table copies."""
        script = """
table ttxcmg010
table ttfacr500

function void set_dates()
{
    txcmg010.docd = tfacr500.docd
    txcmg010.dued = date.num()
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln")
        dmn002_diags = [d for d in diags if d.code == "DMN002"]
        self.assertEqual(len(dmn002_diags), 0)


    def test_tbl003_mandatory_numeric_assigned_zero(self):
        """Asserts TBL003 flags assigning 0 or tfacr500.line to a mandatory numeric field before insert."""
        cache = DataDictionaryCache()
        cache.update_table(
            "txcmg010",
            {
                "line": {"name": "line", "datatype": "long", "isMandatory": True},
            }
        )
        script = """
table ttxcmg010
table ttfacr500

function void process_records()
{
    txcmg010.line = 0
    db.insert(ttxcmg010, db.retry)
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        tbl003_diags = [d for d in diags if d.code == "TBL003"]
        self.assertEqual(len(tbl003_diags), 1)
        self.assertEqual(tbl003_diags[0].severity, "ERROR")
        self.assertIn("Error 205", tbl003_diags[0].message)

    def test_tbl003_non_mandatory_line_allowed_zero(self):
        """Asserts TBL003 does NOT trigger when column is isMandatory: False."""
        cache = DataDictionaryCache()
        cache.update_table(
            "txcmg010",
            {
                "line": {"name": "line", "datatype": "long", "isMandatory": False},
            }
        )
        script = """
table ttxcmg010

function void process_records()
{
    txcmg010.line = 0
    db.insert(ttxcmg010, db.retry)
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        tbl003_diags = [d for d in diags if d.code == "TBL003"]
        self.assertEqual(len(tbl003_diags), 0)


    def test_dmn003_cross_domain_enum_comparison(self):
        """Asserts DMN003 flags cross-domain enum comparisons (e.g. txbsta col vs tfcmg.stdd constant)."""
        cache = DataDictionaryCache()
        cache.update_table(
            "tfacr500",
            {
                "cdf_stdd": {"name": "cdf_stdd", "domain": "txbsta", "datatype": "enum"},
            }
        )
        script = """
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd <> tfcmg.stdd.selected then
        return
    endif
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        dmn003_diags = [d for d in diags if d.code == "DMN003"]
        self.assertEqual(len(dmn003_diags), 1)
        self.assertEqual(dmn003_diags[0].severity, "ERROR")
        self.assertIn("Cross-domain", dmn003_diags[0].message)

    def test_dmn003_integer_literal_on_enum(self):
        """Asserts DMN003 flags integer literals >= 1 compared against enum columns."""
        cache = DataDictionaryCache()
        cache.update_table(
            "tfacr500",
            {
                "cdf_stdd": {"name": "cdf_stdd", "domain": "txbsta", "datatype": "enum"},
            }
        )
        script = """
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd == 1 then
        return
    endif
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        dmn003_diags = [d for d in diags if d.code == "DMN003"]
        self.assertEqual(len(dmn003_diags), 1)
        self.assertEqual(dmn003_diags[0].severity, "ERROR")
        self.assertIn("Integer literal", dmn003_diags[0].message)

    def test_dmn003_zero_comparison_allowed_advisory(self):
        """Asserts DMN003 treats == 0 as WARNING (Advisory) not blocking ERROR."""
        cache = DataDictionaryCache()
        cache.update_table(
            "tfacr500",
            {
                "cdf_stdd": {"name": "cdf_stdd", "domain": "txbsta", "datatype": "enum"},
            }
        )
        script = """
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd == 0 then
        return
    endif
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        dmn003_diags = [d for d in diags if d.code == "DMN003"]
        self.assertEqual(len(dmn003_diags), 1)
        self.assertEqual(dmn003_diags[0].severity, "WARNING")

    def test_dmn003_matching_domain_enum(self):
        """Asserts DMN003 passes cleanly when enum symbol matches column domain."""
        cache = DataDictionaryCache()
        cache.update_table(
            "tfacr500",
            {
                "cdf_stdd": {"name": "cdf_stdd", "domain": "txbsta", "datatype": "enum"},
            }
        )
        script = """
table ttfacr500

function void check_status()
{
    if tfacr500.cdf_stdd <> txbsta.docn.selected then
        return
    endif
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", dd_cache=cache)
        dmn003_diags = [d for d in diags if d.code == "DMN003"]
        self.assertEqual(len(dmn003_diags), 0)


    def test_str001_unsliced_logname_to_user_field(self):
        """Asserts STR001 flags unsliced logname$ assigned to 16-char user fields in cloud mode."""
        script = """
table ttxcmg010

function void set_user()
{
    txcmg010.user = logname$
}
"""
        diags = self.cloud_auditor.audit_content(script, "txcmg0110m100.cln")
        str001_diags = [d for d in diags if d.code == "STR001"]
        self.assertEqual(len(str001_diags), 1)
        self.assertEqual(str001_diags[0].severity, "ERROR")
        self.assertIn("logname$", str001_diags[0].message)

    def test_str001_properly_sliced_logname(self):
        """Asserts STR001 passes when logname$ is properly sliced."""
        script = """
table ttxcmg010

function void set_user()
{
    txcmg010.user = strip$(shiftl$(logname$))(1; 16)
}
"""
        diags = self.cloud_auditor.audit_content(script, "txcmg0110m100.cln")
        str001_diags = [d for d in diags if d.code == "STR001"]
        self.assertEqual(len(str001_diags), 0)

    def test_dbg001_raw_message_in_ui_session(self):
        """Asserts DBG001 flags raw message() in UI session as a WARNING."""
        script = """
table ttxcmg010

function void do_something()
{
    message("befre insert %1s - ...", txcmg010.user)
}
"""
        diags = self.auditor.audit_content(script, "txcmg0110m100.cln", mode="ui")
        dbg001_diags = [d for d in diags if d.code == "DBG001"]
        self.assertEqual(len(dbg001_diags), 1)
        self.assertEqual(dbg001_diags[0].severity, "WARNING")


    def test_sql008_array_subscript_in_host_variable(self):
        """Asserts SQL008 flags array subscripts in SQL host variables (:ident(...)) as ERROR."""
        script = """
table ttfacr500

function void query_invoices(long i)
{
    select tfacr500.*
    from   tfacr500 for update
    where  tfacr500.ttyp = :mark_ttyp(1, i)
    and    tfacr500.ninv = :mark_ninv(i)
    selectdo
        commit.transaction()
    endselect
}
"""
        diags = self.auditor.audit_content(script, "txcmg0510m000.cln")
        sql008_diags = [d for d in diags if d.code == "SQL008"]
        self.assertEqual(len(sql008_diags), 2)
        self.assertTrue(all(d.severity == "ERROR" for d in sql008_diags))
        self.assertIn("mark_ttyp", sql008_diags[0].message)
        self.assertIn("mark_ninv", sql008_diags[1].message)
        self.assertTrue(all("Baan SQL precompiler does not support subscripts" in d.message for d in sql008_diags))

    def test_sql008_scalar_host_variables_pass(self):
        """Asserts SQL008 passes cleanly when host variables are staged scalar identifiers."""
        script = """
table ttfacr500

function void query_invoices()
{
    domain tfgld.ttyp l_ttyp
    domain tfgld.docn l_ninv

    select tfacr500.*
    from   tfacr500 for update
    where  tfacr500.fcom = :comp.num
    and    tfacr500.ttyp = :l_ttyp
    and    tfacr500.ninv = :l_ninv
    selectdo
        commit.transaction()
    endselect
}
"""
        diags = self.auditor.audit_content(script, "txcmg0510m000.cln")
        sql008_diags = [d for d in diags if d.code == "SQL008"]
        self.assertEqual(len(sql008_diags), 0)

    def test_arr002_1d_domain_string_array_warning(self):
        """Asserts ARR002 flags 1D domain string array declarations as WARNING."""
        script = """
domain tccom.bpid mark_itbp(500)
domain tcorno orders(10)
domain tfgld.ttyp mark_ttyp(MAX_MARKED_LINES)
"""
        diags = self.auditor.audit_content(script, "txcmg0510m000.cln")
        arr002_diags = [d for d in diags if d.code == "ARR002"]
        self.assertEqual(len(arr002_diags), 3)
        self.assertTrue(all(d.severity == "WARNING" for d in arr002_diags))
        self.assertIn("mark_itbp", arr002_diags[0].message)
        self.assertIn("orders", arr002_diags[1].message)
        self.assertIn("mark_ttyp", arr002_diags[2].message)
        self.assertTrue(all("Use 2D syntax 'string arr(len, count)'" in d.message for d in arr002_diags))

    def test_arr002_numeric_and_2d_string_arrays_pass(self):
        """Asserts ARR002 passes for numeric/date/enum arrays and 2D string arrays."""
        script = """
domain tcamnt period_totals(50)
domain tfgld.docn mark_ninv(500)
domain tfacr.trec mark_trec(500)
domain tcdate batch_dates(20)
string mark_itbp(9, 500)
domain tccom.bpid single_bp
"""
        diags = self.auditor.audit_content(script, "txcmg0510m000.cln")
        arr002_diags = [d for d in diags if d.code == "ARR002"]
        self.assertEqual(len(arr002_diags), 0)

    def test_arr002_with_dd_cache(self):
        """Asserts ARR002 respects Data Dictionary cache data types."""
        cache = DataDictionaryCache()
        cache.update_domain("cus.str", datatype="string", length=30)
        cache.update_domain("cus.num", datatype="long")
        script = """
domain cus.str custom_arr(100)
domain cus.num num_arr(100)
"""
        diags = self.auditor.audit_content(script, "custom.cln", dd_cache=cache)
        arr002_diags = [d for d in diags if d.code == "ARR002"]
        self.assertEqual(len(arr002_diags), 1)
        self.assertIn("custom_arr", arr002_diags[0].message)


    def test_dal006_with_old_object_values_in_after_save(self):
        """Asserts DAL006 flags direct and transitive with.old.object.values.do() in after.save.object()."""
        script_bad = """
#context_on "declarations"
#include <bic_dam>
#context_off
| Additional generated declarations
table twhinh200
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function void get.old.vals()
{
}
function boolean helper.check()
{
    with.old.object.values.do(get.old.vals)
    return(true)
}
#context_off
#context_on "before.save"
function extern long before.save.object(long mode)
{
    with.old.object.values.do(get.old.vals)
    return(0)
}
#context_off
#context_on "after.save"
function extern long after.save.object(...)
{
    static long mode
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    table.super()
    if helper.check() then
        with.old.object.values.do(get.old.vals)
    endif
    return(0)
}
#context_off
function extern long get.extension.point.version()
{
    return(3)
}
"""
        diags = self.auditor.audit_content(script_bad, "whinh200.cln")
        dal006_diags = [d for d in diags if d.code == "DAL006"]
        self.assertEqual(len(dal006_diags), 2, f"Expected 2 DAL006 errors, got: {dal006_diags}")
        self.assertTrue(all(d.severity == "ERROR" for d in dal006_diags))

    def test_ext004_table_super_before_get_long_arg_and_runtime_modes(self):
        """Asserts EXT004 catches table.super() before get.long.arg() and missing -DAL_NEW/-DAL_UPDATE in Table Extensions."""
        script_bad = """
#context_on "declarations"
#include <bic_dam>
#context_off
| Additional generated declarations
table twhinh431
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function boolean should.sync(long i.mode)
{
    on case i.mode
    case DAL_NEW:
        return(true)
    case DAL_UPDATE:
        return(true)
    endcase
    return(false)
}
#context_off
#context_on "method.is.allowed"
function extern boolean method.is.allowed(long method)
{
    on case method
    case DAL_NEW:
        break
    case DAL_UPDATE:
        break
    endcase
    return(true)
}
#context_off
#context_on "after.save"
function extern long after.save.object(...)
{
    static long mode
    table.super()
    mode = 0
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    if should.sync(mode) then
    endif
    return(0)
}
#context_off
function extern long get.extension.point.version()
{
    return(3)
}
"""
        diags = self.auditor.audit_content(script_bad, "whinh431.cln")
        ext004_diags = [d for d in diags if d.code == "EXT004"]
        self.assertEqual(len(ext004_diags), 3, f"Expected 3 EXT004 errors, got: {[str(d) for d in ext004_diags]}")
        self.assertTrue(any("table.super()" in d.message for d in ext004_diags))
        self.assertTrue(any("-DAL_NEW" in d.message for d in ext004_diags))
        self.assertTrue(any("-DAL_UPDATE" in d.message for d in ext004_diags))

    def test_ext004_and_dal006_compliant_table_extension_passes(self):
        """Asserts compliant Table Extension handling -DAL_NEW/-DAL_UPDATE, reading args before table.super(), and alias capture passes cleanly."""
        script_good = """
#context_on "declarations"
#include <bic_dam>
domain whinh.hsta g.old.hsta
boolean           g.old.captured
#context_off
| Additional generated declarations
table twhinh200
#include <bic_dal2>
#include <bic_tableext>
#context_on "functions"
function capture.old.values()
{
    domain whinh.hsta l.old.hsta
    g.old.captured = false
    select old200.hsta:l.old.hsta
    from   whinh200 old200
    where  old200.orno = :whinh200.orno
    as set with 1 rows
    selectdo
        g.old.hsta = l.old.hsta
        g.old.captured = true
    selectempty
    endselect
}
function boolean should.sync(long i.mode)
{
    if i.mode = DAL_NEW or i.mode = -DAL_NEW then
        return(true)
    endif
    if i.mode = DAL_UPDATE or i.mode = -DAL_UPDATE then
        return(not g.old.captured or g.old.hsta <> whinh200.hsta)
    endif
    return(false)
}
#context_off
#context_on "method.is.allowed"
function extern boolean method.is.allowed(long method)
{
    on case method
    case DAL_NEW:
        break
    case DAL_UPDATE:
        break
    endcase
    return(true)
}
#context_off
#context_on "before.save"
function extern long before.save.object(long mode)
{
    if mode = DAL_UPDATE or mode = -DAL_UPDATE then
        capture.old.values()
    else
        g.old.captured = false
    endif
    return(0)
}
#context_off
#context_on "after.save"
function extern long after.save.object(...)
{
    static long mode
    mode = 0
    if get.argc() >= 1 then
        mode = get.long.arg(1)
    endif
    table.super()
    if should.sync(mode) then
    endif
    g.old.captured = false
    return(0)
}
#context_off
function extern long get.extension.point.version()
{
    return(3)
}
"""
        diags = self.auditor.audit_content(script_good, "whinh200.cln")
        errors_and_warnings = [d for d in diags if d.severity in ("ERROR", "WARNING")]
        self.assertEqual(len(errors_and_warnings), 0, f"Expected 0 issues, got: {[str(d) for d in errors_and_warnings]}")

    def test_cln_ui_session_not_misclassified_as_extension(self):
        """Asserts custom Sessions/*.cln UI scripts without #context_on are not misclassified as Extension Modeler."""
        ui_script = """
|******************************************************************************
|* txinr1110m000  0  VRC B61O a ext
|******************************************************************************
declaration:
    table   ttxinr110
#include <bic_dam>

before.program:
    clean.mess()

functions:
function extern void exec.process()
{
    message("Ready")
}
"""
        for mode in (None, "general"):
            diags = self.auditor.audit_content(ui_script, "Sessions/txinr1110m000.cln", mode=mode)
            ext_diags = [d for d in diags if d.code.startswith("EXT")]
            self.assertEqual(
                len(ext_diags),
                0,
                f"Standard UI .cln should not emit EXT* under mode={mode}: {[str(d) for d in ext_diags]}",
            )

        # Explicit --mode general even on table-named .cln without #context_on must not force extension rules
        diags_tbl_general = self.auditor.audit_content(ui_script, "whinh431.cln", mode="general")
        self.assertEqual([d for d in diags_tbl_general if d.code.startswith("EXT")], [])

        # True extension script with #context_on still triggers EXT003 when unwrapped
        ext_script = """
#context_on "declarations"
#include <bic_tableext>
#context_off
function extern void unwrapped_helper()
{
}
"""
        diags_ext = self.auditor.audit_content(ext_script, "Extension/whinh431.cln", mode="general")
        self.assertTrue(any(d.code == "EXT003" for d in diags_ext))

    def test_dd_txt_and_cdf_importer_and_dd_dir_audit(self):
        """Asserts Table Definitions *.txt and *-cdf.txt import cleanly, expand cmba indices, preserve enum constants, and power --dd-dir audits."""
        tbl_txt = """----- หน้า 1 -----
Date : 26-10-27 [ 16:48, Asi ] Table Definitions by Package / Table / VRC Page : 1
Table : ci sli 220 Manual Sales Invoice Headers Update Reference Message:
Field Name Description Domain Datatype Physic. Mand. Acti Refer. Reference
1 sfcp Financial Company ( cisli.sfcp ) tcncmp Integer 2 Yes Yes tc emm 170 Mandatory
2 msid Manual Sales ID ( cisli.msid ) tcorno String 9 Yes Yes Not applicab
3 rate Rate ( cisli.rate ) tcratc Double 3 8 No Yes Not applicab
4 srtp Source Type ( cisli.srtp ) tcsli.srtp Enumerate 1 Yes Yes Not applicab
5 cmba Not applicab
   sfcp Child Field
   msid Child Field
Index Description Index Parts Dupl Acti
1 2 3 4 5 6 7 8 9 10
1 Financial Company, Manual Sales ID cmba No Yes
2 Rate, Source Type rate srtp Yes Yes
"""
        cdf_txt = """----- หน้า 1 -----
Date : 26-11-13 [ 14:25 ] Customer Defined Fields Page : 1
Table : cisli220 Manual Sales Invoice Headers
Field Multi I.Hidden I.Hidden I.Hidden Data Type Domain List Initial value (name) Calc Acti Avai Origin
bank [ 1 ] Bank Code No No No Yes String tc mcs.str20m No Yes Yes Manual
"""
        with tempfile.TemporaryDirectory() as tmpdir:
            tmp = Path(tmpdir)
            dd_dir = tmp / "Table Definitions"
            dd_dir.mkdir()
            (dd_dir / "cisli220.txt").write_text(tbl_txt, encoding="utf-8")
            (dd_dir / "cisli220-cdf.txt").write_text(cdf_txt, encoding="utf-8")

            # Seed existing cache with rich server enum metadata that must be preserved on merge
            cache_file = tmp / ".ln_dd_cache.json"
            cache_file.write_text(
                json.dumps({
                    "version": "1.0",
                    "tables": {},
                    "domains": {
                        "tcsli.srtp": {
                            "name": "tcsli.srtp",
                            "datatype": "7",
                            "enums": {"sales.order": {"position": "1"}},
                        }
                    },
                }),
                encoding="utf-8",
            )

            dd_cache = DataDictionaryCache(cache_path=cache_file)
            summary = dd_cache.ingest_dd_txt_dir(dd_dir)
            dd_cache.save()

            self.assertGreaterEqual(summary["tables_imported"], 1)
            self.assertTrue(dd_cache.has_table("cisli220"))
            self.assertTrue(dd_cache.has_field("cisli220", "rate"))
            self.assertTrue(dd_cache.has_field("cisli220", "cdf_bank"))
            self.assertEqual(dd_cache.get_field("cisli220", "rate")["datatype"], "2")
            self.assertEqual(dd_cache.get_field("cisli220", "cdf_bank")["domain"], "tcmcs.str20m")
            self.assertEqual(dd_cache.tables["cisli220"]["indices"]["1"], ["sfcp", "msid"])
            self.assertEqual(dd_cache.domains["tcsli.srtp"]["enums"]["sales.order"]["position"], "1")

            # Test on-the-fly --dd-dir in CLI
            script_path = tmp / "check_sli.cln"
            script_path.write_text(
                "declaration:\n    table tcisli220\nfunction void run_it() {\n    cisli220.bad_col = 1\n    cisli220.cdf_bank = \"OK\"\n}\n",
                encoding="utf-8",
            )
            proc = subprocess.run(
                [
                    sys.executable,
                    str(SKILL_ROOT / "scripts" / "audit_4gl.py"),
                    str(script_path),
                    "--mode",
                    "general",
                    "--dd-dir",
                    str(dd_dir),
                    "--format",
                    "json",
                ],
                capture_output=True,
                text=True,
            )
            payload = json.loads(proc.stdout)
            tbl002_msgs = [d["message"] for d in payload["diagnostics"] if d["code"] == "TBL002"]
            self.assertTrue(any("bad_col" in m for m in tbl002_msgs), f"Expected bad_col TBL002, got: {tbl002_msgs}")
            self.assertFalse(any("cdf_bank" in m for m in tbl002_msgs), f"cdf_bank must not trigger TBL002: {tbl002_msgs}")

    def test_new_runtime_trap_and_sql_hygiene_rules(self):
        """Asserts DAL007, STR002, CAV004, DMN004, and SQL009-SQL011 catch real traps without false positives."""
        dd = DataDictionaryCache(
            raw_data={
                "tables": {
                    "whinr110": {
                        "name": "whinr110",
                        "fields": {
                            "item": {"name": "item", "domain": "tcitem", "datatype": "6"},
                            "qstk": {"name": "qstk", "domain": "tcqiv1", "datatype": "2"},
                            "trdt": {"name": "trdt", "domain": "tcdate", "datatype": "14"},
                        },
                        "indices": {"1": ["item", "trdt"]},
                    },
                    "cisli310": {
                        "name": "cisli310",
                        "fields": {
                            "sfcp": {"name": "sfcp", "domain": "tcncmp", "datatype": "3"},
                            "srcp": {"name": "srcp", "domain": "tcncmp", "datatype": "3"},
                            "srtp": {"name": "srtp", "domain": "tcsli.srtp", "datatype": "7"},
                            "orno": {"name": "orno", "domain": "tcorno", "datatype": "6"},
                        },
                        "indices": {
                            "1": ["sfcp", "orno"],
                            "2": ["srcp", "srtp", "orno"],
                        },
                    },
                },
                "domains": {
                    "tcitem": {"name": "tcitem", "datatype": "6"},
                    "tcqiv1": {"name": "tcqiv1", "datatype": "2"},
                    "tcdate": {"name": "tcdate", "datatype": "14"},
                    "tcncmp": {"name": "tcncmp", "datatype": "3"},
                    "tcsli.srtp": {"name": "tcsli.srtp", "datatype": "7"},
                    "tcorno": {"name": "tcorno", "datatype": "6"},
                },
            }
        )

        bad_script = """
declaration:
    table twhinr110
    table tcisli310

function extern long before.save.object(long mode)
{
    dal.set.error.message("@txinr0001")
    return(DALHOOKERROR)
}

function void export_csv()
{
    long fp, y, m, d, hh, mm, ss
    double l_tol
    string line_buf(256)

    fp = seq.open("out.csv", "wt")
    seq.puts(chr$(239) & chr$(187) & chr$(191), fp)
    utc.to.date(whinr110.trdt, y, m, d, hh, mm, ss)
    line_buf = sprintf$("%04d-%02d-%02d", y, m, d)
    seq.puts(line_buf, fp)

    if whinr110.qstk <> 0 then
    endif
    if l_tol = 0 then
    endif

    select cisli310.orno
    from cisli310
    where cisli310.orno = "SO001"
    selectdo
    endselect

    select whinr110.item
    from whinr110
    where whinr110._index1 = {"ITEM1"}
    selectdo
    endselect
}
"""
        diags = self.auditor.audit_content(bad_script, "txinr1110m000.cln", mode="general", dd_cache=dd)
        by_code = {d.code: d for d in diags}
        self.assertIn("DAL007", by_code)
        self.assertEqual(by_code["DAL007"].severity, "ERROR")
        self.assertIn("STR002", by_code)
        self.assertEqual(by_code["STR002"].severity, "ERROR")
        self.assertIn("CAV004", by_code)
        self.assertEqual(by_code["CAV004"].severity, "ERROR")
        self.assertGreaterEqual(sum(1 for d in diags if d.code == "CAV004"), 2)
        self.assertIn("DMN004", by_code)
        self.assertEqual(by_code["DMN004"].severity, "WARNING")
        self.assertIn("SQL009", by_code)
        self.assertEqual(by_code["SQL009"].severity, "WARNING")
        self.assertIn("SQL010", by_code)
        self.assertEqual(by_code["SQL010"].severity, "WARNING")
        self.assertIn("SQL011", by_code)
        self.assertEqual(by_code["SQL011"].severity, "WARNING")

        good_script = """
declaration:
    table twhinr110
    table tcisli310

function extern long before.save.object(long mode)
{
    dal.set.error.message("txinr0001")
    dal.set.error.message("@Literal validation error")
    return(DALHOOKERROR)
}

function void export_csv()
{
    long fp, local_utc, y, m, d, hh, mm, ss
    double l_tol
    domain tcorno l.orno
    string line_buf(256)

    fp = seq.open("out.csv", "wb")
    seq.puts(chr$(239) & chr$(187) & chr$(191), fp)
    local_utc = utc.to.local(whinr110.trdt)
    utc.to.date(local_utc, y, m, d, hh, mm, ss)
    line_buf = sprintf$("%04d-%02d-%02d", y, m, d)
    seq.puts(line_buf, fp)

    if double.cmp(whinr110.qstk, 0.0, 0.0001) <> 0 then
    endif
    if double.cmp(l_tol, 0.0, 0.0001) = 0 then
    endif

    select cisli310.orno:l.orno
    from cisli310
    where cisli310.srcp = 100
    and cisli310.srtp = tcsli.srtp.sales
    and cisli310.orno = "SO001"
    selectdo
    endselect
}
"""
        clean_diags = self.auditor.audit_content(good_script, "txinr1110m000.cln", mode="general", dd_cache=dd)
        for code in ("DAL007", "STR002", "CAV004", "DMN004", "SQL009", "SQL010", "SQL011"):
            self.assertFalse(
                any(d.code == code for d in clean_diags),
                f"Unexpected {code} false positive on compliant script: {[str(d) for d in clean_diags if d.code == code]}",
            )
        self.assertTrue(self.auditor._is_string_domain("tcorno", dd))
        self.assertFalse(self.auditor._is_string_domain("tcqiv1", dd))
        enum_script = "declaration:\n    table tcisli310\nfunction void f() {\n    if cisli310.srtp <> 1 then\n    endif\n}\n"
        enum_diags = self.auditor.audit_content(enum_script, "enum_test.cln", mode="general", dd_cache=dd)
        self.assertTrue(any(d.code == "DMN003" and d.severity == "ERROR" for d in enum_diags))

    def test_dmn002_tcdate_utc_allowed_vs_tfgld_date_error(self):
        """Asserts tcdate is treated as UTC (utc.num() allowed) while Julian tfgld.date triggers DMN002 ERROR."""
        dd = DataDictionaryCache()
        dd.update_table("cisli305", {
            "idat": {"name": "idat", "domain": "tcdate", "datatype": "14"},
        })
        dd.update_table("txcmg010", {
            "docd": {"name": "docd", "domain": "tfgld.date", "datatype": "9"},
        })
        script = """
declaration:
    table tcisli305
    table ttxcmg010
    domain tcdate l.idat
    domain tfgld.date l.docd

function void test_dates()
{
    l.idat = utc.num()
    cisli305.idat = utc.num()
    l.docd = utc.num()
    txcmg010.docd = date.to.utc(2026, 11, 27, 0, 0, 0)
}
"""
        diags = self.auditor.audit_content(script, "txsli3240m000.cln", mode="general", dd_cache=dd)
        dmn002 = [d for d in diags if d.code == "DMN002"]
        self.assertEqual(len(dmn002), 2, f"Expected 2 DMN002 errors only on tfgld.date targets: {[str(d) for d in dmn002]}")
        self.assertTrue(any("l.docd" in d.message for d in dmn002))
        self.assertTrue(any("txcmg010.docd" in d.message for d in dmn002))
        self.assertFalse(any("idat" in d.message for d in dmn002))

    def test_cav005_extern_passed_as_ref_same_file_and_cross_dll(self):
        """Asserts CAV005 flags extern variables passed to ref parameters both intra-file and via #pragma used dll."""
        with tempfile.TemporaryDirectory() as tmpdir:
            root = Path(tmpdir)
            lib_dir = root / "tx" / "library" / "sli"
            ses_dir = root / "tx" / "session" / "sli"
            lib_dir.mkdir(parents=True)
            ses_dir.mkdir(parents=True)
            (lib_dir / "txslidll0001.lib").write_text(
                '<?xml version="1.0" encoding="UTF-8" standalone="no"?><DR_Library><name>txslidll0001</name>'
                '<Source><expression>function extern void txslidll0001.unpack(string i.buf, ref domain tctran o.ttyp)\n{\n}\n</expression></Source></DR_Library>',
                encoding="utf-8",
            )
            ses_script = """
declaration:
    #pragma used dll otxslidll0001
    extern domain tctran dlg.ttyp
    domain tctran l.ttyp

functions:
function void local.helper(ref domain tctran o.val)
{
}

function extern void run.me()
{
    txslidll0001.unpack("A", dlg.ttyp)
    local.helper(dlg.ttyp)
    txslidll0001.unpack("A", l.ttyp)
    local.helper(l.ttyp)
}
"""
            ses_file = ses_dir / "txsli3240m000.cln"
            ses_file.write_text(ses_script, encoding="utf-8")
            diags = self.auditor.audit_path(ses_file, mode="general")
            cav005 = [d for d in diags if d.code == "CAV005"]
            self.assertEqual(len(cav005), 2, f"Expected 2 CAV005 warnings, got: {[str(d) for d in cav005]}")
            self.assertTrue(all(d.severity == "WARNING" for d in cav005))
            self.assertTrue(all("dlg.ttyp" in d.message for d in cav005))

    def test_dmn001_uncached_info_vs_cached_error(self):
        """Asserts uncached domains emit 1 INFO notice and cached missing domains emit ERROR."""
        script = """
declaration:
    domain tcrean l.bad1
    domain tcmcs.str10 l.bad2
"""
        diags_uncached = self.auditor.audit_content(script, "uncached.cln", mode="general")
        dmn001_info = [d for d in diags_uncached if d.code == "DMN001"]
        self.assertEqual(len(dmn001_info), 1)
        self.assertEqual(dmn001_info[0].severity, "INFO")

        dd = DataDictionaryCache()
        dd.domains["tctran"] = {"name": "tctran", "datatype": "string"}
        diags_cached = self.auditor.audit_content(script, "cached.cln", mode="general", dd_cache=dd)
        dmn001_err = [d for d in diags_cached if d.code == "DMN001" and d.severity == "ERROR"]
        self.assertEqual(len(dmn001_err), 2)


if __name__ == "__main__":
    unittest.main()
