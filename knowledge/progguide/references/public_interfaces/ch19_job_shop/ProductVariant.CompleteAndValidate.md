# ProductVariant.CompleteAndValidate

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for ProductVariant
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 680-680

```baan
DLL:   tiextpcfapi
This function is available from 2026.11 (KB3676270).
Syntax: long ProductVariant.CompleteAndValidate(
domain  tccpva           iProductVariant,
domain  tcyesno          iRevalidateVariant,
domain  tcyesno          iOverwriteSalesPrice,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This public interface will complete missing features and
option sets within a product variant based on LN product
configuration constraints. The interface also provides
the option to revalidate the completed product variant
and recalculate and update its sales price as required.
Pre:    db.retry.point must be set.
Post:   Commit or abort the transaction.
Input:  iProductVariant         - Product Variant (Mandatory).
iRevalidateVariant      - Control for revalidating a validated
product variant.
iOverwriteSalesPrice    - Control for overwriting sales price.
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Success.
<> 0                    - Error occurred during complete and
validate product variant.
```
