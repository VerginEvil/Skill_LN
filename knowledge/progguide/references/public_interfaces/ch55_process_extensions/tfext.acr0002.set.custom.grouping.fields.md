# tfext.acr0002.set.custom.grouping.fields

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for Invoice
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2130-2131

```baan
Syntax: long tfext.acr0002.set.custom.grouping.fields(
ref             string           o.grouping.fields() )
Usage:        Expl:
Use this Process Extension to use custom grouping criteria in the
process Send Documents to Factor (tfacr2212m000).
Via this method, one or more fields can be defined in a
(comma separated) string. Those defined fields will be
used as extra grouping criteria.
The standard process will use the below pre-defined fields
already for grouping of the documents (if option 'Grouping by
Due Date' is set):
tfacr200.opbp,
tfacr200.itbp,
tfacr200.ccur,
tfacr200.cfrs,
tfacr200.dued
So, via this method, EXTRA grouping attributes can be defined.
Note that only attributes of below tables may be used:
Open Items( Sales Invoices & Receipts) (tfacr200)
Also Customer Defined Fields (CDF), added to this table, can be
used as extra grouping fields.
EXAMPLE:
If the grouping must also be done on Transaction Type (tfacr200.ttyp)
and an own CDF field (tfacr200.cdf_0001), this method
should return:
o.grouping.fields = "tfacr200.ttyp, tfacr200.cdf_0001"
return(0)
Note: the total number of grouping criteria is limited to 16.
That means that the already available grouping criteria plus the
extra defined in this process extension can be max 16.
Grouping fields are only used for the non-recourse flow.
Pre:    N.A.
Post:   N.A.
Input:  N.A.
Output: o.grouping.fields       - String with extra grouping
fields (comma separated)
Maximum string length is 500 (sb).
Return:         0               - Success
DALHOOKERROR    - When an error occurs in setting
the grouping fields.
```
