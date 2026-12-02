"""Tests for scripts/developer/kb_pipeline/convert_pdf_manual.py (stdlib unittest only)."""
from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "developer" / "kb_pipeline"))

from convert_pdf_manual import (  # noqa: E402
    ChapterRange,
    build_chapter_ranges,
    build_onprem_availability_matrix,
    clean_page_lines,
    convert_pages_to_chapters,
    render_manual_index,
    slugify_title,
)


class TocRangeTests(unittest.TestCase):
    def test_slugify_title(self):
        self.assertEqual(slugify_title("OData REST APIs (ttadv2570m700)"), "odata_rest_apis_ttadv2570m700")
        self.assertEqual(slugify_title("Personalizing reports - basics"), "personalizing_reports_basics")

    def test_build_chapter_ranges_skips_contents_and_clamps(self):
        toc = [
            (1, "Contents", 3),
            (1, "About this guide", 4),
            (1, "Requirements", 5),
            (2, "Sub req", 5),
            (1, "OData REST APIs (ttadv2570m700)", 6),
        ]
        ranges = build_chapter_ranges(
            toc,
            page_count=10,
            skip_titles={"contents"},
            filename_map={"Requirements": "reqs.md"},
        )
        self.assertEqual(len(ranges), 3)
        self.assertEqual(ranges[0].filename, "ch01_about_this_guide.md")
        self.assertEqual((ranges[0].start_page, ranges[0].end_page), (4, 4))
        self.assertEqual(ranges[1].filename, "reqs.md")
        self.assertEqual((ranges[1].start_page, ranges[1].end_page), (5, 5))
        self.assertEqual(ranges[2].filename, "ch03_odata_rest_apis_ttadv2570m700.md")
        self.assertEqual((ranges[2].start_page, ranges[2].end_page), (6, 10))


class CleanLinesTests(unittest.TestCase):
    def test_strips_running_headers_footers_normalizes_bullets_and_neutralizes_false_links(self):
        raw_pages = [
            (
                "Infor LN OData REST API Development Guide (Cloud) | 6\n"
                "OData REST APIs (ttadv2570m700)\n"
                "Sub req\n"
                "\u2022 First bullet\n"
                "\u25aa Second bullet\n"
                "Use [Alt](key) and [name](value) safely, plus [valid](http://example.com).\n"
                "Clean\x00nul byte.\n"
                "6 | Infor LN OData REST API Development Guide (Cloud)\n"
            )
        ]
        md = clean_page_lines(
            raw_pages,
            chapter_title="OData REST APIs (ttadv2570m700)",
            subheadings={"sub req": 2},
            source_pdf="Infor LN OData.pdf",
        )
        self.assertNotIn("\x00", md)
        self.assertTrue(md.startswith("# OData REST APIs (ttadv2570m700)\n"))
        self.assertIn("## Sub req", md)
        self.assertIn("- First bullet", md)
        self.assertIn("- Second bullet", md)
        self.assertNotIn("Infor LN OData REST API Development Guide (Cloud) | 6", md)
        self.assertNotIn("6 | Infor LN", md)
        self.assertNotIn("[Alt](key)", md)
        self.assertIn("[valid](http://example.com)", md)


class ChapterConversionAndPruneTests(unittest.TestCase):
    def test_convert_pages_to_chapters_and_prune_stale(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "extensions"
            out.mkdir(parents=True)
            stale = out / "odata_rest_api_extension_point.md"
            stale.write_text("# stale\n", encoding="utf-8")

            toc = [
                (1, "Contents", 1),
                (1, "Introduction", 2),
                (1, "Table extension point", 3),
            ]
            pages = ["Contents page", "Intro body\n", "Table hook body\n"]
            ranges = build_chapter_ranges(
                toc,
                page_count=len(pages),
                skip_titles={"contents"},
                filename_map={
                    "Introduction": "introduction.md",
                    "Table extension point": "table_extension_point.md",
                },
            )
            stats = convert_pages_to_chapters(
                pages,
                ranges,
                toc,
                out,
                source_pdf="Ext 202612.pdf",
                prune=True,
            )
            self.assertEqual(stats["written"], 2)
            self.assertEqual(stats["pruned"], 1)
            self.assertFalse(stale.exists())
            self.assertTrue((out / "introduction.md").is_file())
            self.assertTrue((out / "table_extension_point.md").is_file())

    def test_render_manual_index(self):
        chapters = [
            ChapterRange(1, "About", "ch01_about.md", 4, 4),
            ChapterRange(2, "Modeler", "ch02_modeler.md", 5, 10),
        ]
        idx = render_manual_index(
            title="Test Index",
            subtitle="Summary",
            chapter_prefix="odata",
            chapters=chapters,
        )
        self.assertIn("# Test Index", idx)
        self.assertIn("[About](odata/ch01_about.md)", idx)
        self.assertIn("[Modeler](odata/ch02_modeler.md)", idx)


class OnPremMatrixTests(unittest.TestCase):
    def test_build_onprem_availability_matrix_deduplicates_with_cloud_links(self):
        with tempfile.TemporaryDirectory() as tmp:
            cloud_pi = Path(tmp) / "public_interfaces"
            (cloud_pi / "ch49_exchange").mkdir(parents=True)
            (cloud_pi / "ch49_exchange" / "ExchangeScheme.RegularImport.md").write_text("# x\n", encoding="utf-8")
            (cloud_pi / "ch55_process_extensions").mkdir(parents=True)
            (cloud_pi / "ch55_process_extensions" / "MCP.ServiceCategoryMapping.md").write_text("# y\n", encoding="utf-8")

            pages = [
                "Chapter 2 Public Interfaces for Exchange\n"
                "ExchangeScheme.RegularImport\n"
                "DLL:\n"
                "daextxchapi\n"
                "This function is available from KB2321682.\n",
                "Chapter 8 Process Extensions\n"
                "Process Extensions for MCP\n"
                "MCP.ServiceCategoryMapping\n"
                "This process extension is available from KB3700001.\n",
            ]
            md, entries = build_onprem_availability_matrix(
                pages,
                cloud_pi,
                source_pdf="OnPrem 108 102026.pdf",
            )
            self.assertEqual(len(entries), 2)
            self.assertIn("[ExchangeScheme.RegularImport](ch49_exchange/ExchangeScheme.RegularImport.md)", md)
            self.assertIn("KB2321682", md)
            self.assertIn("[MCP.ServiceCategoryMapping](ch55_process_extensions/MCP.ServiceCategoryMapping.md)", md)
            self.assertIn("KB3700001", md)


if __name__ == "__main__":
    unittest.main()
