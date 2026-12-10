# tdext.sls0010.determine.language.for.print.sales.quote

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for Sales
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2308-2308

```baan
Syntax: long tdext.sls0010.determine.language.for.print.sales.quote(
domain  tcqono           i.sales.quote,
domain  tccom.bpid       i.sold.to.bp,
domain  tcclan           i.language.from.standard.logic,
ref     domain  tcclan           o.language )
Usage:        Expl:   Use this process extension to determine the language that must
be used when printing the given sales quote.
The extension is invoked after the standard logic has determined
the language. The standard result is passed via
i.language.from.standard.logic, allowing the
extension to inspect it and either accept or replace it.
Pre:    N.A.
Post:   N.A.
Input:  i.sales.quote           - Sales Quote
i.sold.to.bp            - Sold to Business Partner
i.language.from.standard.logic
- The language as determined by the
standard logic.
Output: o.language              - The language as determined by the
extension.
Return: 0                       - Success.
<> 0                    - When an error occurs.
LN will fall back to standard logic.
```
