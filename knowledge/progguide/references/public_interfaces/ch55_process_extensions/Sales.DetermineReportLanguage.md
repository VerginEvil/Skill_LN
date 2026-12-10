# Sales.DetermineReportLanguage

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for Sales
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2307-2307

```baan
Determine customer specific report language that must be used in Sales.
This process extension is available from 2026.12 (KB3692826).
Technical information for this process extension:
Usage:        This Process Extension enables a customer-specific report language to be
set through an extension, instead of using the default language
determined by standard LN logic.
The extension provides hooks that allow the report language to be
customized when printing:
- Sales Quotes (tdsls1401m000)
- Sales Order Acknowledgements (tdsls4401m000)
These hooks are called whenever a document is printed from the listed
sessions.
To implement this process extension, you need to implement the following method(s):
```
