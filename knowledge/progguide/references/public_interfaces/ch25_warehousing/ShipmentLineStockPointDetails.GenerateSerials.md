# ShipmentLineStockPointDetails.GenerateSerials

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for ShipmentLineStockPointDetail
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1212-1213

```baan
DLL:   whextinhapi
This function is available from 2026.12 (KB3695397).
Syntax: long ShipmentLineStockPointDetails.GenerateSerials(
domain  whinh.shpm       iShipment,
domain  tcpono           iShipmentLine,
domain  tcmcs.long       iSequence,
domain  tcpono           iOwnershipSequence,
domain  tcuef.mask       iSerialNumberMask,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface generates serial numbers for Shipment
Line Stock Point Details (whinh433).
For each Stock Point Detail record with an empty Serial Number
(cser), a serial number is generated based on the provided
mask or the standard LN mask search path and stored in the
record. If a Stock Point Detail covers more than one unit,
the record is split into individual serial lines so that each
unit receives its own serial number.
If the item on the Shipment Line is not serialized, the
function returns 0 without processing.
Pre:    db.retry.point()
Post:   abort.transaction() or commit.transaction()
Input:  iShipment               - Shipment; Mandatory.
iShipmentLine           - Shipment Line; Mandatory.
iSequence               - Distribution Sequence; Optional.
If left 0, Stock Point Details are not
filtered by Distribution Sequence.
iOwnershipSequence      - Ownership Sequence; Optional.
If left 0, Stock Point Details are not
filtered by Ownership Sequence.
iSerialNumberMask       - Serial Number Mask; Optional.
If left empty, the standard LN search
path for serial number masks is used
(as defined by Item or Item Group in
Serial Number Masks by Item/Item Group
(tcibd4505m100)).
If a mask is provided, it will be used
for the serial number generation instead
of the standard search path.
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0 - Serial numbers have been generated successfully.
<> 0 - Error.
```
