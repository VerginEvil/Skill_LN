# ProductionOrder.UpdateMaterialToIssueRejectedQuantity

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for ProductionOrder
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 793-794

```baan
DLL:   tiextsfcapi
This function is available from 2026.11 (KB3676914).
Syntax: long ProductionOrder.UpdateMaterialToIssueRejectedQuantity(
domain  tcsite           iSite,
domain  tcpdno           iProductionOrder,
domain  tcpono           iMaterialPosition,
domain  tcuef.effn       iEffectivityUnit,
domain  tcqcp1           iQuantityToReject,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   Use this Public Interface to update the Additional Quantity
Rejected field for a Production Order Material Position.
Pre:    A db.retry.point must be set.
Post:   Commit or abort the transaction.
Input:  iSite                   - Site (Mandatory when the Site
concept is active).
iProductionOrder        - Production Order (Mandatory,
must be in iSite).
iMaterialPosition       - Material Position (Mandatory).
iEffectivityUnit        - Effectivity Unit (Mandatory when
units in material distribution).
iQuantityToReject       - The Quantity to set the Additional
Quantity Rejected field to
(Mandatory).
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use “Exception” related
functions to retrieve related
information.
Return: 0                       - The Additional Quantity Rejected
field has been updated.
<> 0                    - The Additional Quantity Rejected
field has not been updated.
```
