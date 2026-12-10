# ttext.web0001.get.mcp.categories

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for MCP
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2167-2168

```baan
Syntax: boolean ttext.web0001.get.mcp.categories(
ref             string           o.categories() )
Usage:        Expl:   Use this method to define MCP categories that are not already
defined by LN itself.
MCP categories are used in the context of AI Agents to group
OData services that functionally belong together. Typically, in
GenAI a single AI Agent is created for each category. In this
way, an AI Agent can be limited such that it only has access to
services that belong to that category.
To see what Application, Extension and Tools MCP categories
currently are defined, you can start session MCP Categories
(ttwebmcpcatui) which lists all these categories.
You define categories by assigning a comma separated string to
the o.categories output argument. You MUST use str.assign() to
do the assignment. You can use concat$() to create the comma
separated string, like this:
str.assign(o.categories, concat$(",",
"Food and Beverage",
"Fashion"))
Note: defining a category that in the future might become a
standard LN Application or Tools category is no problem; at the
moment the list of MCP categories is retrieved via the
LnODataMcpServer any duplicate category names are removed.
Pre:    -
Post:   -
Input:  -
Output: o.categories    - a comma separated list of categories;
you MUST use str.assign() to assign the
categories;
you can use concat$() to create the comma
separated string
Return: true    - if any categories were assigned to o.categories
false   - no categories were assigned to o.categories
```
