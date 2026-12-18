# Infor LN Studio Declarative Authoring Schema Guide

Specification and guide for generating Build 0640 schema-true Infor LN Studio components declaratively from `schema.yaml` or via single-component CLI/MCP calls using the native Rust `skill-ln` binary.

---

## 1. Multi-Component Schema Specification (`schema.yaml`)

A declarative `schema.yaml` supports all **12 TDE component types** (`domains`, `tables`, `sessions`, `reports`, `labels`, `libraries`, `menus`, `messages`, `questions`, `functions`, `additionals`, `business_objects`):

```yaml
version_id: B61O_a_ext
application: EXTce01107

labels:
  - name: txcmg0110m100.cmd1
    description: Generate Billing
    context: 10           # 1=field, 2=session/table/index/menu, 3=enum, 10=FormCommand
    language: 2
    height: 1
    keyword: GENERATE B
    variants:             # optional multi-variant array
      - { context: 10, language: 2, description: Generate Billing, height: 1 }

domains:
  - name: txcmg.remk
    package: tx
    datatype: string
    length: 100
    maxLength: 100
    minLength: 1
    displayFormat: ""
    alignment: 5          # 1=left..5=none
    conversion: 4         # 1=upper..4=none
    description: Billing Remarks
  - name: txcmg.amnt
    package: tx
    datatype: numeric
    totalDigits: 15
    fractionDigits: 2
    range: "0..999999999"
    rangeMessage: "Amount must be positive"
    roundingMethod: 4
    divideFactor: 0
    description: Billing Amount
  - name: txcmg.stat
    package: tx
    datatype: enum
    totalDigits: 20       # Enum domains emit <Facet><type>totalDigits</type>
    description: Batch Status
    constants:
      - { position: 10, name: open, description: Open }
      - { position: 20, name: approved, description: Approved }

tables:
  - code: txcmg011
    description: Billing Batch Header
    package: tx
    module: cmg
    has_dal: true         # set false to omit embedded DAL <DR_Module>
    fields:
      - name: btno
        domain: tcmcs.long
        type: long
        is_primary_key: true
        is_unique: true
        is_mandatory: true
        is_nullable: false
        display_length: 9
        columnDepth: 0
      - name: remk
        domain: txcmg.remk
        type: string
        length: 100
      - name: ckey
        type: combined
        combined: [btno, remk]
    indices:
      - id: 1
        columns: [btno]
        primary_key: true
        unique: true
    references:
      - reference_table: tccom100
        name: ref_tccom100
        companyField: comp
        delete_rule: not_delete_restricted
        update_rule: restrict
        multiplicity: one_to_many
        from_columns: [bpid]
        to_columns: [bpid]

sessions:
  - code: txcmg0110m100
    description: Billing Batch MMT Controller
    type: mmt_controller  # maintain_details, mmt_controller, satellite, display, process, print
    table: txcmg011
    satellites: [txcmg0510m000]
    reports: [txcmg04010100]
    synchronized_children: [txcmg0512m000]
    standard_commands:
      - { name: add.set, active: true, defaultcommand: false, startcommand: false }
    form_commands:        # emitted inside <Form> per Build 0640 schema
      - { name: exec.user.0, function: generate.billing, label_code: txcmg0110m100.cmd1, description: Generate Billing, showAsButton: true }
    form_groups:
      - { groupID: 1, parentGroup: 0, firstChildGroup: 2, virtualGroup: true }
      - { groupID: 2, parentGroup: 1, groupHeader: Header, repeating: true }
    fields:
      - { name: btno, label_code: txcmg011.btno, groupID: 2, row: 1, col: 44, sequence_number: 1, mandatory: true }

reports:
  - code: txcmg04010100
    description: Billing Batch Summary
    paper_width: 132      # supports 80 or 132 columns
    input_fields:
      - { fieldname: txcmg011.btno, domain: tcmcs.long, is_table_field: true, sort_sequence: 1, sort_mode: 1 }
    layouts:
      - layout_type: detail   # 1=before.report, 2=header, 3=before.field, 4=detail, 5=after.field, 6=after.report, 7=footer
        rows: 2
        columns: 132
        inputField: txcmg011.btno
        output_fields:
          - { print_expression: txcmg011.btno, domain: tcmcs.long, row: 1, col: 1, len: 9 }
    script: ""            # optional; empty script creates a valid layout-only report

libraries:
  - code: txibddllitem01
    type: dll
    source_type: "6"
    module_relationships:
      - { moduleName: tcmcsdll0001, position: 1 }
    description: Item General DLL

menus:
  - code: txgld0000m001
    description: Enhancements Menu
    choices:
      - { position: 10, type: session, target: txcmg0110m100, description: Billing Batch, filterLibrary: "", filterFunction: "" }

messages:
  - { code: txcmg0001, severity: "3", language: 2, description: Billing Batch Closed, text: "Batch %1$s is closed." }

questions:
  - { code: txcmg0002, severity: "2", domain: tcyesno, default_answer: yes, language: 2, text: "Finalize batch?" }

functions:
  - { code: txcmgf001, description: Tax Helper Function }

additionals:
  - { code: txcmgcfg, description: Billing Config, keyword1: billing, content: "{\"enabled\":true}" }

business_objects:
  - { code: txcmgbo1, description: Billing Document BO, application: EXTce01107, type_of_business_object: document, schema_version: "1.0", maintainedInStudio: true } # Build 0640 DR_BusinessObject has flat properties only (no child Attribute/Method nodes)
```

---

## 2. Generation Commands, `--push` & End-to-End `pipeline`

Every generation command accepts `--push` (and MCP `ln_create_component` accepts `push: true`) to validate against `tde_schema_0640.json` and execute dependency-ordered `DR_Create -> CheckOut -> Put`:

```bash
# Generate individual or full-schema components (append --push to upload in DD order)
skill-ln table --spec schema.yaml --output-dir "<act_dir>" [--push]
skill-ln domain --spec schema.yaml --output-dir "<act_dir>" [--push]
skill-ln session --spec schema.yaml --output-dir "<act_dir>" [--push]
skill-ln library --spec schema.yaml --output-dir "<act_dir>" [--push]
skill-ln menu --spec schema.yaml --output-dir "<act_dir>" [--push]
skill-ln component --spec schema.yaml --output-dir "<act_dir>" [--push]

# Server-wizard report generation via DR_Report.Generate
skill-ln report --code txcmg04010100 --from-server --table txcmg011 --paper-width 132 --activity "<act_dir>" [--push]

# Full autonomous pipeline: Generate -> SyncAdmin -> Validate [--fix] -> Put --all-created -> Compile
skill-ln pipeline --spec schema.yaml --output-dir "<act_dir>" [--auto-fix] [--skip-build]
```

---

## 3. Single-XML TDE Layout & Validation Invariants

1. **Canonical Bare-Root Single-Line XML**: All 12 generators emit `<?xml version="1.0" encoding="UTF-8" standalone="no"?>` with bare `<DR_*>` root elements (no synthetic `xmlns`), proper 5-char XML escaping (`&`, `<`, `>`, `"`, `'`), and `<Version>` blocks validated offline against `tde_schema_0640.json` in `validate` Layer 2.
2. **Directory Placement**:
   - Module-scoped (`.tbl`, `.ses`, `.lib`, `.rpt`, `.fnc`, `.add`, `.bus`): `{pkg}/{type}/{mod}/{name}.{ext}`
   - Global (`domain`, `label`, `message`, `question`, `menu`): `{pkg}/{type}/{name}.{ext}`
3. **Table Column Labels**: When table `code` already begins with `package` (e.g. `txcmg011` in `tx`), `yaml_compiler` emits `<descriptionReference>` and `.lbl` paths as `{tcode}.{field}` (`tx/label/txcmg011.{field}.lbl`) without double-prefixing `txtx` (override via explicit `label_code` if matching a server label).
4. **DAL2 & Server Domain Checks**: `validate` Layer 4 automatically runs `audit-4gl` in `dal2` mode on `.tbl` DAL scripts; `--online` validates report `<InputField>` / `<ReportOutputField>` domains against server `GetComponentDetails` results.
