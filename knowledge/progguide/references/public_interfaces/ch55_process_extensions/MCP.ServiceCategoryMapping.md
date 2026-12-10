# MCP.ServiceCategoryMapping

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for MCP
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2167-2167

```baan
Handle MCP Service Category Mapping.
This process extension is available from 2026.11 (KB3705190).
Technical information for this process extension:
Usage: This process extension can be used to map OData Services to MCP categories and
vice versa. An MCP service category is a grouping of OData Services that
functionally belong together.
Typically, a category maps to a single AI Agent in GenAI. Such an AI agent is
meant to interact with all OData Services that belong to the MCP category for
which the AI Agent is defined.
With this process extension you can:
1. Define new MCP service categories.
LN already provides categories like Procurement, Sales, Financials, Service,
Project Management, etc. When the tx package contains OData Services that
require one or more new categories, the list of MCP categories can be
extended.
2. Specify what services belong to a category.
This is done by returning a list of prefixes for a given category. The prefix
consists of the first N characters of an OData Service code. For example: if
all OData Services in module txabc belong to a given category, the prefix to
return is: txabc
3. Specify the category (or categories) of a given service.
A service may belong to multiple categories, e.g., a service for certain
master data entities may be used by several AI Agents and thus falls into
multiple categories.
To implement this process extension, you need to implement the following method(s):
```
