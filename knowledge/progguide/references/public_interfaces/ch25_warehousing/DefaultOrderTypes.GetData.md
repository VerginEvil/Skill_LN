# DefaultOrderTypes.GetData

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for DefaultOrderType
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1361-1362

```baan
DLL:   whextinhapi
This function is available from 2026.11 (KB3695391).
Syntax: long DefaultOrderTypes.GetData(
domain  whinh.oorg       iOrderOrigin,
domain  tcorno           iOrderNumber,
domain  tcwset           iOrderSet,
ref             boolean          oRecordFound,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function determines the Default Order Types by Origin
(whinh020) for a given warehousing order.
If oRecordFound is true, the whinh020 record is current
and all its fields (including CDF) can be accessed directly.
Pre:    N.a.
Post:   If oRecordFound = true, the whinh020 table contains the current
Default Order Types by Origin record. All fields
of whinh020 (including CDF fields) are accessible.
Input:  iOrderOrigin            - Order Origin; Mandatory
iOrderNumber            - Order Number; Mandatory
iOrderSet               - Order Set; Mandatory
Output: oRecordFound            - True if a matching Default Order Types
by Origin record was found and whinh020
is current. False otherwise.
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0: OK, <> 0: Error
```
