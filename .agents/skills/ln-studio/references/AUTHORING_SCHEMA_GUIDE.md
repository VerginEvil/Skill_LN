# Infor LN Studio Declarative Authoring Schema Guide

Specification and guide for generating Infor LN Studio components declaratively from YAML schemas using the native Rust CLI (`skill-ln`).

---

## 1. Multi-Component Schema Specification

A declarative `schema.yaml` file defines domains, tables, sessions, libraries, and menus in a unified, versioned document:

```yaml
version_id: B61O_a_ext
application: EXTce01107

domains:
  - name: txcmg.remk
    package: tx
    datatype: string
    length: 100
    description: Billing Remarks
  - name: txcmg.stat
    package: tx
    datatype: enum
    description: Batch Status
    constants:
      - { value: 1, name: open, label: Open }
      - { value: 2, name: approved, label: Approved }
      - { value: 3, name: closed, label: Closed }

tables:
  - code: txcmg011
    description: Billing Batch Header
    package: tx
    module: cmg
    fields:
      - name: btno
        domain: tcmcs.long
        type: long
        mandatory: true
      - name: remk
        domain: txcmg.remk
        type: string
        length: 100
      - name: stat
        domain: txcmg.stat
        type: enum
    indices:
      - id: 1
        columns: [btno]
        primary_key: true

sessions:
  - code: txcmg0110m100
    description: Billing Batch MMT Controller
    type: mmt_controller
    table: txcmg011
    satellites: [txcmg0510m000, txcmg0512m000]
    form_commands:
      - { name: exec.user.0, function: generate.billing, label_code: txcmg0110m100.cmd1, description: Generate Billing }

libraries:
  - code: txibddllitem01
    module: ibd
    type: dll
    description: Item General DLL

menus:
  - code: txgld0000m001
    module: gld
    description: Enhancements Menu
    choices:
      - { position: 10, type: session, target: txcmg0110m100, description: Billing Batch }
```

---

## 2. Component Generation Commands

Generate individual components or the entire specification in a single command:

```bash
# Generate Table, Labels, and Domains
skill-ln table --spec schema.yaml --output-dir ./components

# Generate Domain XML independently
skill-ln domain --spec schema.yaml --output-dir ./components

# Generate Session XML (Maintain, MMT Controller, or Satellite)
skill-ln session --spec schema.yaml --output-dir ./components

# Generate Library XML (Standard DLL)
skill-ln library --spec schema.yaml --output-dir ./components

# Generate Menu XML & Labels
skill-ln menu --spec schema.yaml --output-dir ./components

# Generate ALL components declared in schema
skill-ln component --spec schema.yaml --output-dir ./components

# Full autonomous generation pipeline (generate -> sync-admin -> validate --fix -> build)
skill-ln pipeline --spec schema.yaml --output-dir ./components --auto-fix
```

---

## 3. Single-XML TDE Layout Architecture

All generated components adhere strictly to authentic Eclipse Infor LN Studio Single-XML TDE layout rules:

1. **Self-Contained Single XML**: Each component is an authentic XML file (`.tbl`, `.ses`, `.lib`, `.dmn`, `.lbl`, `.mnu`, `.rpt`, `.msg`, `.qst`, `.fnc`, `.add`).
2. **Directory Placement**:
   - Module-scoped components (`.tbl`, `.ses`, `.lib`, `.rpt`, `.fnc`, `.add`): `{package}/{component_type}/{module}/{name}.{ext}`
   - Global components (`domain`, `label`, `message`, `question`, `menu`): `{package}/{component_type}/{name}.{ext}`
3. **Embedded Script Logic**: 4GL source logic (DAL scripts, UI scripts, library source) is stored inside `<expression>` tags within the XML file.
4. **Server-Backed Label & Domain Sync**: `component --spec schema.yaml` generates `.lbl` files with `<LabelVariant>` (`context` `1`/`2`/`3`/`10`, exact description length, 10-char `keyword`) and `.dmn` files with `<documentation/>` and enum `totalDigits`. Push all newly created components in dependency order via `skill-ln put-component --all-created` before LN Studio sync (`validate --fix` will NOT fabricate offline `.lbl` stubs).
