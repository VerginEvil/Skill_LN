# MaintenanceSalesOrderLine.ConvertToPartReceipt

> Chapter: Chapter 27 Public Interfaces for Service
>
> Group: Public Interfaces for MaintenanceSalesOrderLine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1532-1533

```baan
DLL:   tsextmscapi
This function is available from 2026.11 (KB3693786).
Syntax: long MaintenanceSalesOrderLine.ConvertToPartReceipt(
domain  tcorno           iMaintenanceSalesOrder,
domain  tcpono           iMaintenanceSalesOrderLine,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl.:  This function converts a Part Maintenance Line to a Part
Receipt Line. This function provides the same functionality
as the Convert to Part Receipt action in session Maintenance
Sales Order Part Lines (tsmsc1110m000).
Pre:    No open database transaction should be present (so before
calling this function the existing database transactions should
either have been aborted or committed).
Call ProcessingOptionSet.Create() to obtain iProcessingOptionSet.
Post:   This function does its own database handling, so there is no
need to specify a db.retry.point() before calling this function
and to abort/commit the transactions afterwards.
Delete the option set by calling ProcessingOptionSet.Delete().
Input:  iMaintenanceSalesOrder
Maintenance Sales Order. Mandatory.
iMaintenanceSalesOrderLine
Part Maintenance Line to be converted. Mandatory.
iProcessingOptionSet
Processing Option Set: a processing option set number
referring to a processing option set.
Mandatory.
NAME                    TYPE                    DEFAULT
================================================================
ReceiptReason           domain  tccdis          ""
Receipt Reason; must have Reason Type Return Goods.
Mandatory.
ReceiptSite             domain  tcsite          original value
Receipt Site.
Mandatory if empty on the Part Maintenance Line when
Sites is active for Operations.
ReceiptWarehouse        domain  tccwar          original value
Receipt Warehouse.
Mandatory if empty on the Part Maintenance Line.
SerialStatus            domain  tscfg.cfst      original value
Serial Status after conversion.
Only applicable when the Item on the Part Line is a
Serialized Item.
Applicable values:
tscfg.cfst.actv
tscfg.cfst.dftv
tscfg.cfst.wkcn
tscfg.cfst.tbrc
SalesPrice              domain  tcpric          original value
Sales Price for the Part Receipt Line.
When not provided, this field will not be changed.
ApplyCoverageOnCoverageLine
domain  tcyesno         original value
When Yes, coverage is applied on the Coverage Line.
When not provided, this field will not be changed.
UseResidualValue        domain  tcyesno         original value
When Yes, the Residual Value is used.
When not provided, this field will not be changed.
ResidualValueLocal      domain  tcpric          original value
ResidualValueReporting1 domain  tcpric          original value
ResidualValueReporting2 domain  tcpric          original value
The three elements of the Residual Value of the
Serialized Item.
Only applicable if UseResidualValue is YES, or when
UseResidualValue is not provided and Use Residual
Value on the Part Maintenance Line is already YES.
When not provided, this field will not be changed.
Output:
ExceptionMessage
The last message if any message is found. If more than
one message is given, these are present in the
oExceptionID.
oExceptionID
An ID that refers to the exception information. Use the
functions in Exception to get all relevant information.
Return: 0       - No error; however, error messages can have been set.
<> 0    - An error occurred.
```
