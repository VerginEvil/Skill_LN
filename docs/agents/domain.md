# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- **`docs/glossary/GLOSSARY.md`** (or `GLOSSARY-MAP.md` at repo root if multi-context)
- **`docs/adr/`**: read ADRs that touch the area you're about to work in.
- **`docs/plans/`**: read tickets, specifications, and roadmap plans.

If any of these files don't exist, **proceed silently**. Don't flag their absence; don't suggest creating them upfront. The `/domain-modeling` skill creates them lazily when terms or decisions actually get resolved.

## File structure

Single-context repo:

```
/
├── docs/
│   ├── glossary/
│   │   └── GLOSSARY.md
│   ├── adr/
│   │   ├── 0001-plan-skill-update-and-coding-best-practices.md
│   │   └── ...
│   └── plans/
│       ├── Tickets.md
│       └── ...
├── .agents/
│   ├── rules/
│   └── skills/
│       ├── erp-ln-progguide/
│       └── ln-studio/
├── knowledge/
│   ├── progguide/
│   └── studio/
└── scripts/
```

## Use the glossary's vocabulary

When your output names a domain concept (in an issue title, a refactor proposal, a hypothesis, a test name), use the term as defined in `docs/glossary/GLOSSARY.md`. Don't drift to synonyms the glossary explicitly avoids.

If the concept you need isn't in the glossary yet, that's a signal: either you're inventing language the project doesn't use (reconsider) or there's a real gap (note it for `/domain-modeling`).

## Flag ADR conflicts

If your output contradicts an existing ADR, surface it explicitly rather than silently overriding:

> _Contradicts ADR-0007 (...), but worth reopening because…_
