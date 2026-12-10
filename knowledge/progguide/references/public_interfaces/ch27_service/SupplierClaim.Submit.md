# SupplierClaim.Submit

> Chapter: Chapter 27 Public Interfaces for Service
>
> Group: Public Interfaces for SupplierClaim
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1590-1590

```baan
DLL:   tsextcmmapi
This function is available from 2026.11 (KB3697494).
Syntax: long SupplierClaim.Submit(
domain  tcorno           iSupplierClaim,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   Use this function to submit a Supplier Claim.
Note that because of the automatic processing of warehousing
orders, the system commits the database transactions in this
function.
Therefore, it is not necessary to set a db.retry.point()
before calling this function, and abort/commit after this
function, because that is already handled within this function.
Pre:    -
Post:   This function sets a retry-point and will commit/abort
the transaction.
Input:  iSupplierClaim
Supplier Claim: Mandatory
iProcessingOptionSet
This argument is currently unused and must be 0.
Output: oExceptionMessage
The last message if any message is found. If more than
one message is given, these are present in the
oExceptionID.
oExceptionID
An ID that refers to the exception information. Use the
functions in Exception to get all relevant information.
Return: 0       - No error
<> 0    - An error occurred
```
