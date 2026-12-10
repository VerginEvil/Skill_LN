# Introduction

> Source: `Infor LN ExtensionsDevelopment Guide 202612.pdf`

The main goal of extensibility is to develop the last-mile functionality for your organization without changing
the core standard software components. You use only the public interfaces of the standard application.
In this way, you can develop the extensions separate from the standard components. This leads to a situation
that upgrading the standard software does not result in additional costs for upgrading customizations.
Extensions “survive” the upgrades.
This table shows the types of extensibility in Infor LN:
Tool
Features
Type
LN standard,
through User Inter-
face.
Hide/unhide fields, add customer-defined fields, conditional
coloring, personalize menus and forms, suppress dialog boxes /
messages, set defaults
Personalize
LN Extension Mod-
eler
Add fields and logic to existing forms / BODs / web services; add
field hooks and commands to existing tables and forms; add
secondary table to existing forms; add customer defined fields
to existing IR push reports.
Note:  Not all features are available in Infor LN 10.5.1.
Tailor
LN Studio
Create new tables, domains, labels, screens, sessions, modules,
libraries, messages, etc.
Extend
LN Studio
Create new BODs and web services, and call SOAP web services
from extensions
Integrate

## Supported LN versions

The extensibility concept is available with LN 10.5 or later, and with some limitations*) it is also available for
LN 10.3 and 10.4.x if Enterprise Server 10.5 (Tools) is installed.
*) Limitations extensibility in 10.3 and 10.4.x:
•
Report extensibility: Native LN reports must be copied to own VRC, TIV-number must be increased to at
least 2020 and the report must be recompiled.
•
Session extensibility: (Easy) filtering on additional form fields is not possible.
•
BOD extensibility: The BODs must be on 10.5 level to be able to extend them. Check KB 22945150. The
related KBs with “Extension Modeler” in the description are the ones that must be applied.

## Licensing

To use the full Extensibility features of LN the development license (product ID 10146) is required.
Without this development license, you cannot create new tables, domains and script components.
