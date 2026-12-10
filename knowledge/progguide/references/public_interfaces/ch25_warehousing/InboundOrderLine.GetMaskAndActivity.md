# InboundOrderLine.GetMaskAndActivity

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for InboundOrderLine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1117-1117

```baan
DLL:   whextinhapi
This function is available from 2026.12 (KB3688423).
Syntax: long InboundOrderLine.GetMaskAndActivity(
domain  whinh.oorg       iOrderOrigin,
domain  tcorno           iOrderNumber,
domain  tcpono           iOrderLine,
domain  tcpono           iOrderSequence,
ref     domain  tcpmsk           oProcedureMask,
ref     domain  tcmcs.st20m      oActivity mb,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function retrieves the procedure mask and activity for
an inbound order line.
Pre:    N.a.
Post:   N.a.
Input:  iOrderOrigin    - Order Origin; Mandatory
iOrderNumber    - Order Number; Mandatory
iOrderLine      - Order Line Mandatory (can be zero)
iOrderSequence- Order Line Sequence Mandatory (can be zero)
Output: oProcedureMask - Procedure mask
oActivity - Activity
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0: OK, <> 0: Error
```
