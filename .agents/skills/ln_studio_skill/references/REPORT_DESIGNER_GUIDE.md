# LNUI Report Designer Personalization Guide (`.zip` / `reportPersonalizations` XML)

Authoritative guide for inspecting, editing, validating, and packaging Infor LNUI Report Designer personalizations alongside LN Studio `DR_Report` (`.rpt`) components.

---

## 1. Report Boundary Decision Matrix

| Change Scope | Authoritative Artifact & Tool | Why |
|---|---|---|
| Visual layout, column order/widths, labels, titles, fonts, alignments | **LNUI Report Designer (`report_personalization_*` `.zip`)** via `skill-ln report-pers` | LNUI compiles personalizations into `g.pers.obj.id`, overriding standard layout rendering at runtime. |
| Sorting (`r.sort()`), break/grouping (`before.*`/`after.*`), new report input fields, 4GL report script | **LN Studio `DR_Report` (`*.rpt`)** + **personalization XML parity** | `repgen` generates `r.sort()`, `r.write.seq.file()`, and `r.break.control()` strictly from base `DR_Report` `<InputField>` metadata. |
| Additional fields, datasets, or text line filters on standard reports | **Extension Modeler (`tx*`)** + Report Designer | Expose `ext.*` fields via Report Extension, then bind them in Report Designer layouts. |

---

## 2. Export Package & Root-Level ZIP Contract

An LNUI Report Designer export archive contains up to 4 entries at the **archive root** (never wrapped inside an outer `<report_code>/` directory):

| Entry | Role & Rules |
|---|---|
| `ExportConfiguration_h` | XML `<header>` recording export date, `applicationRelease`, `${BSE}\tmp\report_d\<report>.zip`, `<range reportFrom="..." reportTo="...">`, and `<level user="..." company="..." demRole="...">`. |
| `report_personalization_<level>_<nn>` | Main `<reportPersonalizations version="1.0" level="1">` XML payload (e.g. `report_personalization_user_01`). |
| `report_images.xml` | `<images>` manifest mapping `<image guid="...">` to scope (`culv`, `cpac`, `cmod`, `crep`, `udrc`, `vari`). May be empty `<images/>`. |
| `report_images/<guid_file>` | Extensionless binary image blobs. Any `/` inside XML `guid` maps to `_` on disk (e.g. `gwTmu.../w` -> `gwTmu..._w`). |

- **Root-Level ZIP Rule (`RPD002`)**: Compressing a parent folder via Windows Explorer nests files under `<report>/ExportConfiguration_h`, causing LNUI import to display no details and fail with `No data within selection`. Always build the archive with `skill-ln report-pers pack <dir>` using POSIX `/` paths at root, and select **Overwrite** when re-importing over an existing personalization.
- **Privacy & Redaction**: Preserve `ExportConfiguration_h` (`user`, `Userfrom`, `Userto`) and `report_images.xml` (`udrc`) / `personalizationFor` values inside the export archive for LNUI re-import, and redact user identifiers in shared specs or documentation.

---

## 3. `reportPersonalizations` XML Anatomy & Editing Rules

### Hierarchy & Active Layout Layers
```
reportPersonalizations[@version, @level]
 └─ cpac[@cpackage] > cmod[@cmodule] > crep[@creport]
     └─ persFor[@personalizationFor, @variant] > pxml > report
         ├─ properties > property[name="pageWidth"]   (typically 132)
         ├─ inputfields > inputfield > properties
         └─ layouts > layout[@pers, @seqPers] > row > (id | bgitem | image | text | field | label | special)
```

Each `<layout>` carries a `pers` attribute and optional `exprPers` property:
- `pers="no"` — Unpersonalized base layout stub (often empty).
- `pers="yes"` — Active personalized override of a standard layout (`header.1`, `after.*`, `footer.1`). **Target `pers="yes"`** for standard layout edits.
- `pers="new"` — User-added variant layout. Active when `exprPers` is non-zero/non-false; **suppressed** when `exprPers` is `"0"` or starts with `"0 "` (e.g. `"0 and checked.footer = true"`).

### Lossless XML & Column Geometry Rules
1. **Preserve Raw Format (`RPD003`)**: Real LNUI exports use UTF-8 **without BOM**, **LF (`\n`)** line endings, and `<?xml version="1.0"?>`. Preserve `<value/>` self-closing tags and `&quot;` entities inside `<value>`; avoid pretty-printers that rewrite line endings to CRLF or reformat entities.
2. **`<text>` vs `<field>` Headers**: Header labels may appear either as `<text>` (`name="text"`) or `<field>` string literals (`name="printExpression"` with `&quot;...&quot;`). Check and widen `printLength` whenever renaming labels (e.g. `"Account Code"` needs `printLength >= 12`).
3. **1-Based Column Geometry (`RPD005`)**: Every printable element spans `[column, column + printLength - 1]` within `pageWidth` (`132`). Keep `<field>`/`<text>` XML child order synchronized left-to-right with `column` (`RPD009`), keep header columns aligned with matching detail/group/footer columns, and prevent same-row overlaps unless elements carry distinct `printCondition` expressions.

---

## 4. Dual-Layer Sort Parity & Zero-Row Base Layout Trap

### Schema Differences (`.rpt` vs `reportPersonalizations`)
| Layer | Root Element | `sortSequence` | `sortMode` | Controls |
|---|---|---|---|---|
| **Base `DR_Report` (`.rpt`)** | `<DR_Report>` | **0-based** (`0, 1, 2...`; `99` = unsorted) | Numeric (`1`=None, `2`=Asc, `3`=Desc/Presorted) | `repgen` `r.sort()`, `r.write.seq.file()`, break control |
| **LNUI Personalization** | `<reportPersonalizations>` | **1-based** (`1, 2, 3...`; `99` = unsorted) | String (`none`, `ascending`, `descending`, `sorted`) | Visual layout DLL (`g.pers.obj.id`) & Report Designer UI |

Sorted `<inputfield>` / `<InputField>` elements precede unsorted (`none` / `99`) elements in both files.

### Zero-Row Base Layout Trap (`RPD011`)
When base `.rpt` `<Layout>` entries have `<rows>0</rows>`, 100% of visible output comes from `g.pers.obj.id`. If `.rpt` sort order diverges from `report_personalization_*` or `.rpt` is compiled *after* importing the personalization, layouts can render completely blank.

**Mandatory Order When Changing Sorting + Personalization:**
1. Close any open `.rpt` editor tab in Eclipse LN Studio so the IDE does not overwrite disk edits from memory.
2. Update sort order identically in both `DR_Report` (`.rpt`, 0-based) and `report_personalization_*` (1-based).
3. Refresh (`F5`) in LN Studio, **Put & Compile** `.rpt` on the server **first**.
4. Pack and **Import** the `.zip` in LNUI (selecting **Overwrite**) so `g.pers.obj.id` compiles against the updated base report metadata.

---

## 5. Standard Workflow & Validation Rules (`skill-ln report-pers`)

Follow **`Inspect-Active-Layout -> Edit -> Validate -> Root-Zip-Pack -> Compile-Before-Import`**:

```bash
skill-ln report-pers inspect <dir_or_zip> --active-only
skill-ln report-pers validate <dir_or_zip> [--rpt <file.rpt>] [--strict]
skill-ln report-pers pack <dir> [--out <file.zip>]
skill-ln report-pers unpack <file.zip> [--out <dir>]
```

| Code | Severity | Check |
|---|---|---|
| `RPD001` | `ERROR` | Missing required bundle files or malformed XML / wrong root tag |
| `RPD002` | `ERROR` | `.zip` entries nested in wrapper folder, backslashes `\`, or path traversal `..` |
| `RPD003` | `ERROR` | UTF-8 BOM or CRLF (`\r\n`) in `report_personalization_*` |
| `RPD004` | `ERROR` | `report_images.xml` GUID (`/` -> `_`) parity mismatch with `report_images/` |
| `RPD005` | `ERROR` | Active layout column overlap (same/empty `printCondition`) or `> pageWidth` overflow |
| `RPD006` | `ERROR` | Duplicate `<inputfield>` or invalid 1-based `sortSequence` / `none` ordering |
| `RPD007` | `ERROR` | Dual-Layer Sort Parity mismatch against `--rpt` `DR_Report` `<InputField>` |
| `RPD008` | `WARNING` | Active `<text>` / string literal clipping (`len > printLength`) or `printLength < dataLength` |
| `RPD009` | `WARNING` | `<row>` printable elements out of left-to-right `column` XML order |
| `RPD010` | `WARNING` | `ExportConfiguration_h` report code mismatch with `<cpac><cmod><crep>` |
| `RPD011` | `WARNING` | All `.rpt` base `<Layout>` entries have `<rows>0</rows>` (compile `.rpt` before LNUI import) |

---

## 6. Official Report Designer Development Guide (Release 2026.12)

Full text of *Infor LN Report Designer Development Guide (Cloud and On-premises)* (59 pages, Release 2026.12):

| # | Chapter | Key Topics | Reference |
|---|---|---|---|
| 1 | About this guide | Scope, audience, related guides | [report_designer/ch01_about_this_guide.md](report_designer/ch01_about_this_guide.md) |
| 2 | Introduction | LNUI Report Designer overview and concepts | [report_designer/ch02_introduction.md](report_designer/ch02_introduction.md) |
| 3 | General tasks | Opening, saving, previewing, managing layouts | [report_designer/ch03_general_tasks.md](report_designer/ch03_general_tasks.md) |
| 4 | Personalizing reports - basics | Page properties, fields, labels, formatting, sort order | [report_designer/ch04_personalizing_reports_basics.md](report_designer/ch04_personalizing_reports_basics.md) |
| 5 | Personalizing reports - advanced | Expressions, datasets, conditions, custom formulas | [report_designer/ch05_personalizing_reports_advanced.md](report_designer/ch05_personalizing_reports_advanced.md) |
| 6 | Troubleshooting in the Report Designer | Common diagnostics and resolution steps | [report_designer/ch06_troubleshooting_in_the_report_designer.md](report_designer/ch06_troubleshooting_in_the_report_designer.md) |
| 7 | Copying or deploying personalizations | Exporting, importing, copying across levels | [report_designer/ch07_copying_or_deploying_personalizations.md](report_designer/ch07_copying_or_deploying_personalizations.md) |
| 8 | Exporting to Excel | Excel export layout rules and cell mapping | [report_designer/ch08_exporting_to_excel.md](report_designer/ch08_exporting_to_excel.md) |
| 9 | New report creation | Creating reports from scratch in Report Designer | [report_designer/ch09_new_report_creation.md](report_designer/ch09_new_report_creation.md) |

