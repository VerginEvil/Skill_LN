# OutboundOrderLine.CreateProjectedShipmentLine

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for OutboundOrderLine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1270-1271

```baan
DLL:   whextinhapi
This function is available from 2026.11 (KB3675746).
Syntax: long OutboundOrderLine.CreateProjectedShipmentLine(
domain  whinh.oorg       iOrderOrigin,
domain  tcorno           iOrderNumber,
domain  tcpono           iOrderLine,
domain  tcpono           iOrderSequence,
domain  tcmcs.long       iShipmentPlanningSequence,
boolean          iSetCarrier,
domain  tccfrw           iCarrier,
boolean          iSetTransportCategory,
domain  tccom.trmd       iTransportCategory,
boolean          iSetPlannedDeliveryDate,
domain  tcdate           iPlannedDeliveryDate,
boolean          iSetShipment,
domain  whinh.shpm       iShipment,
ref             boolean          oDataProcessed,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function creates projected shipments line for the
order line / shipment planning sequence and predefined shipment.
Pre:    This dll contains logical transactions with retry and commit.
Post:   N.A.
Input:  iOrderOrigin    - Order Origin (Mandatory)
iOrder          - Order Number (Mandatory)
iOrderLine      - Order Line (Optional)
iOrderSequence  - Order Line Sequence (Optional)
iShipmentPlanningSequence - Shipment Planning Sequence
(Optional)
iSetCarrier     - Set Carrier
iCarrier        - Carrier
iSetTransportCategory - Set Transport Category
iTransportCategory       - Transport Category
iSetPlannedDeliveryDate - Set Planned Delivery Date
iPlannedDeliveryDate        - Planned Delivery Date
iSetShipment    - Set Shipment
iShipment       - Shipment (Mandatory if i.set.shipment = True)
Output: oDataProcessed- Shipment Line created.
oExceptionMessage       - The last message if any message is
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
