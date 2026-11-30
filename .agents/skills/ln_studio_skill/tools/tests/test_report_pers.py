#!/usr/bin/env python3
"""Unit tests for LNUI Report Designer personalization tool (`ln_report_pers.py`)."""

import io
import os
import sys
import tempfile
import unittest
import zipfile
from contextlib import redirect_stdout
from pathlib import Path
from typing import Optional
from unittest import mock

TOOLS_DIR = Path(__file__).resolve().parent.parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import ln_report_pers as rp
import ln_component_builder as builder


def _build_sample_bundle(
    root_dir: Path,
    *,
    report_code: str = "txrep040111001",
    cpac: str = "tx",
    cmod: str = "rep",
    crep: str = "040111001",
    use_crlf: bool = False,
    use_bom: bool = False,
    include_slash_guid: bool = True,
    create_images: bool = True,
    overlap_active: bool = False,
    overlap_inactive: bool = False,
    overlap_cond_diff: bool = False,
    overflow_width: bool = False,
    clip_text: bool = False,
    clip_literal: bool = False,
    unsorted_xml_order: bool = False,
    duplicate_inputfield: bool = False,
    bad_sort_seq: bool = False,
    cfg_report_from: Optional[str] = None,
) -> Path:
    bundle = root_dir / report_code
    bundle.mkdir(parents=True, exist_ok=True)
    rfrom = cfg_report_from or report_code

    export_cfg = (
        '<?xml version="1.0"?>\n'
        "<header>\n"
        "\t<date>2026-11-30 12:00:00Z</date>\n"
        "\t<user>devuser</user>\n"
        "\t<version>1.0</version>\n"
        "\t<applicationRelease>25</applicationRelease>\n"
        "\t<selectionInfo>\n"
        f'\t\t<FileInfo file="${{BSE}}\\tmp\\report_d\\{rfrom}.zip" additionalFile.cpac="" additionalFile.cmod="" additionalFile.pblb=""/>\n'
        "\t\t<reportPersonalization>\n"
        f'\t\t\t<range reportFrom="{rfrom}" reportTo="{rfrom}" variantfrom="" variantto="ZZZZZZ"/>\n'
        '\t\t\t<level user="1" company="0" demRole="0" Userfrom="devuser" Userto="devuser" Compfrom="0" Compto="9999" demRolefrom="" demRoleto="ZZZ"/>\n'
        "\t\t</reportPersonalization>\n"
        "\t</selectionInfo>\n"
        "</header>\n"
    )
    (bundle / "ExportConfiguration_h").write_bytes(export_cfg.encode("utf-8"))

    guid = "abc123/xyz" if include_slash_guid else "abc123xyz"
    img_xml = (
        f'<?xml version="1.0"?><images>'
        f'<image guid="{guid}"><pers culv="1" cpac="{cpac}" cmod="{cmod}" crep="{crep}" udrc="devuser" vari=""/></image>'
        f"</images>"
    )
    (bundle / "report_images.xml").write_bytes(img_xml.encode("utf-8"))
    if create_images:
        img_dir = bundle / "report_images"
        img_dir.mkdir(exist_ok=True)
        (img_dir / guid.replace("/", "_")).write_bytes(b"\x89PNG\r\n\x1a\nFAKE")

    # Inputfields
    inp_nodes = [
        '<inputfield><properties>'
        '<property><name>field</name><value>tfgld018.docn</value></property>'
        '<property><name>sortMode</name><value>ascending</value></property>'
        '<property><name>sortSequence</name><value>1</value></property>'
        '</properties></inputfield>',
        '<inputfield><properties>'
        '<property><name>field</name><value>r.dbcr</value></property>'
        '<property><name>sortMode</name><value>ascending</value></property>'
        f'<property><name>sortSequence</name><value>{"5" if bad_sort_seq else "2"}</value></property>'
        '</properties></inputfield>',
        '<inputfield><properties>'
        '<property><name>field</name><value>r.leac</value></property>'
        '<property><name>sortMode</name><value>none</value></property>'
        '<property><name>sortSequence</name><value>99</value></property>'
        '</properties></inputfield>',
    ]
    if duplicate_inputfield:
        inp_nodes.append(inp_nodes[0])

    # Row elements
    hdr_col2 = 15 if overlap_active else 20
    hdr_len1 = 5 if clip_text else 16
    lit_len = 5 if clip_literal else 15
    overflow_col = 125 if overflow_width else 110

    f_dept = (
        '<text><properties>'
        '<property><name>text</name><value>Department</value></property>'
        '<property><name>column</name><value>3</value></property>'
        f'<property><name>printLength</name><value>{hdr_len1}</value></property>'
        '<property><name>alignment</name><value>centre</value></property>'
        '</properties></text>'
    )
    f_acct = (
        '<field><properties>'
        '<property><name>printExpression</name><value>&quot;Account Code&quot;</value></property>'
        f'<property><name>column</name><value>{hdr_col2}</value></property>'
        f'<property><name>printLength</name><value>{lit_len}</value></property>'
        '<property><name>alignment</name><value>centre</value></property>'
        '</properties></field>'
    )
    f_amt = (
        '<field><properties>'
        '<property><name>printExpression</name><value>r.amnt</value></property>'
        f'<property><name>column</name><value>{overflow_col}</value></property>'
        '<property><name>printLength</name><value>15</value></property>'
        '<property><name>dataLength</name><value>15</value></property>'
        '<property><name>alignment</name><value>right</value></property>'
        '</properties></field>'
    )
    row_elems = [f_acct, f_dept, f_amt] if unsorted_xml_order else [f_dept, f_acct, f_amt]

    cond_row_xml = ""
    if overlap_cond_diff:
        cond_row_xml = (
            '<row><id>header.2.3</id>'
            '<field><properties><property><name>printExpression</name><value>"A"</value></property>'
            '<property><name>column</name><value>10</value></property><property><name>printLength</name><value>10</value></property>'
            '<property><name>printCondition</name><value>mode = 1</value></property></properties></field>'
            '<field><properties><property><name>printExpression</name><value>"B"</value></property>'
            '<property><name>column</name><value>10</value></property><property><name>printLength</name><value>10</value></property>'
            '<property><name>printCondition</name><value>mode = 2</value></property></properties></field>'
            '</row>'
        )

    inactive_col2 = 5 if overlap_inactive else 20
    pers_xml = (
        '<?xml version="1.0"?>\n'
        '<reportPersonalizations version="1.0" level="1">\n'
        f'<cpac cpackage="{cpac}"><cmod cmodule="{cmod}"><crep creport="{crep}">\n'
        '<persFor personalizationFor="devuser" variant="" vari_clab="" vari_desc="">\n'
        '<pxml><report>\n'
        '<properties><property><name>pageWidth</name><value>132</value></property></properties>\n'
        f'<inputfields>{"".join(inp_nodes)}</inputfields>\n'
        '<layouts>\n'
        '<layout pers="no"><id>header.1</id><row><id>header.1.1</id></row></layout>\n'
        '<layout pers="yes"><id>header.2</id>'
        f'<row><id>header.2.2</id>{"".join(row_elems)}</row>'
        f'{cond_row_xml}'
        '</layout>\n'
        '<layout pers="new"><id>header.2.1</id>'
        '<properties><property><name>exprPers</name><value>0</value></property></properties>'
        '<row><id>header.2.1.1</id>'
        '<text><properties><property><name>text</name><value>X</value></property>'
        '<property><name>column</name><value>1</value></property><property><name>printLength</name><value>10</value></property></properties></text>'
        '<text><properties><property><name>text</name><value>Y</value></property>'
        f'<property><name>column</name><value>{inactive_col2}</value></property><property><name>printLength</name><value>10</value></property></properties></text>'
        '</row></layout>\n'
        '</layouts>\n'
        '</report></pxml></persFor></crep></cmod></cpac></reportPersonalizations>\n'
    )
    if use_crlf:
        pers_xml = pers_xml.replace("\n", "\r\n")
    raw_bytes = pers_xml.encode("utf-8")
    if use_bom:
        raw_bytes = b"\xef\xbb\xbf" + raw_bytes
    (bundle / "report_personalization_user_01").write_bytes(raw_bytes)
    return bundle


def _write_sample_rpt(
    dest: Path,
    *,
    sorted_fields=("tfgld018.docn", "r.dbcr"),
    zero_rows: bool = True,
) -> Path:
    inps = []
    for idx, fname in enumerate(sorted_fields):
        inps.append(
            f"<InputField><fieldname>{fname}</fieldname><sortSequence>{idx}</sortSequence><sortMode>2</sortMode></InputField>"
        )
    inps.append("<InputField><fieldname>r.leac</fieldname><sortSequence>99</sortSequence><sortMode>1</sortMode></InputField>")
    rows_val = "0" if zero_rows else "3"
    rpt_xml = (
        '<?xml version="1.0" encoding="UTF-8" standalone="no"?>'
        "<DR_Report>"
        f"<InputFields>{''.join(inps)}</InputFields>"
        f"<Layouts><Layout><layoutName>header.2</layoutName><rows>{rows_val}</rows></Layout></Layouts>"
        "</DR_Report>"
    )
    dest.write_text(rpt_xml, encoding="utf-8")
    return dest


class TestReportPers(unittest.TestCase):
    def test_clean_validate_pack_unpack_roundtrip(self):
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            bundle = _build_sample_bundle(td_p)
            res = rp.validate_report_pers(bundle)
            self.assertEqual(res["status"], "PASS", res)
            self.assertEqual(res["errorCount"], 0)
            self.assertEqual(res["warningCount"], 0)

            pack_res = rp.pack_report_pers(bundle)
            zp = Path(pack_res["outputZip"])
            self.assertTrue(zp.is_file())

            # Validate directly from .zip
            zip_val = rp.validate_report_pers(zp)
            self.assertEqual(zip_val["status"], "PASS", zip_val)

            # Unpack into separate folder and verify byte parity
            unpacked = td_p / "unpacked"
            rp.unpack_report_pers(zp, out_dir=unpacked)
            self.assertEqual(
                (bundle / "report_personalization_user_01").read_bytes(),
                (unpacked / "report_personalization_user_01").read_bytes(),
            )
            self.assertTrue((unpacked / "report_images" / "abc123_xyz").is_file())

    def test_rpd001_missing_required_file(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = _build_sample_bundle(Path(td))
            (bundle / "ExportConfiguration_h").unlink()
            res = rp.validate_report_pers(bundle)
            self.assertEqual(res["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD001" for d in res["diagnostics"]))

    def test_rpd002_nested_wrapper_zip_fails(self):
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            bundle = _build_sample_bundle(td_p)
            bad_zip = td_p / "wrapped.zip"
            with zipfile.ZipFile(bad_zip, "w") as zf:
                for root, _, files in os.walk(bundle):
                    for fn in files:
                        fp = Path(root) / fn
                        rel = Path("txrep040111001") / fp.relative_to(bundle)
                        zf.write(fp, rel.as_posix())
            res = rp.validate_report_pers(bad_zip)
            self.assertEqual(res["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD002" for d in res["diagnostics"]))

    def test_rpd003_crlf_and_bom_fail(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = _build_sample_bundle(Path(td), use_crlf=True, use_bom=True)
            res = rp.validate_report_pers(bundle)
            self.assertEqual(res["status"], "FAIL")
            rpd003 = [d for d in res["diagnostics"] if d["code"] == "RPD003"]
            self.assertEqual(len(rpd003), 2)

    def test_rpd004_image_mismatch(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = _build_sample_bundle(Path(td), create_images=False)
            res = rp.validate_report_pers(bundle)
            self.assertEqual(res["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD004" for d in res["diagnostics"]))

            # Extra unreferenced image also fails
            (bundle / "report_images").mkdir(exist_ok=True)
            (bundle / "report_images" / "abc123_xyz").write_bytes(b"ok")
            (bundle / "report_images" / "extra_unused").write_bytes(b"extra")
            res2 = rp.validate_report_pers(bundle)
            self.assertEqual(res2["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD004" and "extra_unused" in d["location"] for d in res2["diagnostics"]))

    def test_rpd005_overlap_and_overflow_respects_inactive_and_conditions(self):
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            b1 = _build_sample_bundle(td_p / "c1", overlap_active=True)
            r1 = rp.validate_report_pers(b1)
            self.assertEqual(r1["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD005" and "overlap" in d["message"].lower() for d in r1["diagnostics"]))

            b2 = _build_sample_bundle(td_p / "c2", overflow_width=True)
            r2 = rp.validate_report_pers(b2)
            self.assertEqual(r2["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD005" and "pageWidth" in d["message"] for d in r2["diagnostics"]))

            # Inactive exprPers="0" overlap + distinct printCondition overlap should PASS
            b3 = _build_sample_bundle(td_p / "c3", overlap_inactive=True, overlap_cond_diff=True)
            r3 = rp.validate_report_pers(b3)
            self.assertEqual(r3["status"], "PASS", r3)

    def test_rpd006_duplicate_and_bad_sort_sequence(self):
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            b1 = _build_sample_bundle(td_p / "dup", duplicate_inputfield=True)
            r1 = rp.validate_report_pers(b1)
            self.assertTrue(any(d["code"] == "RPD006" and "Duplicate" in d["message"] for d in r1["diagnostics"]))

            b2 = _build_sample_bundle(td_p / "seq", bad_sort_seq=True)
            r2 = rp.validate_report_pers(b2)
            self.assertTrue(any(d["code"] == "RPD006" and "sortSequence" in d["message"] for d in r2["diagnostics"]))

    def test_rpd007_and_rpd011_rpt_parity_and_zero_row_trap(self):
        with tempfile.TemporaryDirectory() as td:
            td_p = Path(td)
            bundle = _build_sample_bundle(td_p)

            rpt_ok = _write_sample_rpt(td_p / "ok.rpt", sorted_fields=("tfgld018.docn", "r.dbcr"), zero_rows=True)
            res_ok = rp.validate_report_pers(bundle, rpt_path=rpt_ok)
            self.assertEqual(res_ok["status"], "PASS")
            self.assertTrue(any(d["code"] == "RPD011" and d["severity"] == "WARNING" for d in res_ok["diagnostics"]))

            # Strict promotes RPD011 warning to FAIL
            res_strict = rp.validate_report_pers(bundle, rpt_path=rpt_ok, strict=True)
            self.assertEqual(res_strict["status"], "FAIL")

            rpt_bad = _write_sample_rpt(td_p / "bad.rpt", sorted_fields=("tfgld018.docn", "r.leac"), zero_rows=False)
            res_bad = rp.validate_report_pers(bundle, rpt_path=rpt_bad)
            self.assertEqual(res_bad["status"], "FAIL")
            self.assertTrue(any(d["code"] == "RPD007" and d["severity"] == "ERROR" for d in res_bad["diagnostics"]))

    def test_rpd008_rpd009_rpd010_warnings_and_strict(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = _build_sample_bundle(
                Path(td),
                clip_text=True,
                clip_literal=True,
                unsorted_xml_order=True,
                cfg_report_from="txrep999999999",
            )
            res = rp.validate_report_pers(bundle)
            self.assertEqual(res["status"], "PASS")
            codes = {d["code"] for d in res["diagnostics"]}
            self.assertTrue({"RPD008", "RPD009", "RPD010"}.issubset(codes), codes)

            res_strict = rp.validate_report_pers(bundle, strict=True)
            self.assertEqual(res_strict["status"], "FAIL")

    def test_inspect_and_builder_cli_dispatch(self):
        with tempfile.TemporaryDirectory() as td:
            bundle = _build_sample_bundle(Path(td), overlap_inactive=True)
            insp = rp.inspect_report_pers(bundle, active_only=True)
            self.assertEqual(insp["reportCode"], "txrep040111001")
            self.assertEqual(len(insp["layouts"]), 1)
            self.assertEqual(insp["layouts"][0]["id"], "header.2")

            buf = io.StringIO()
            with mock.patch.object(sys, "argv", ["ln_component_builder.py", "report-pers", "validate", str(bundle), "--json"]):
                with redirect_stdout(buf):
                    builder.main()
            self.assertIn('"status": "PASS"', buf.getvalue())


if __name__ == "__main__":
    unittest.main()
