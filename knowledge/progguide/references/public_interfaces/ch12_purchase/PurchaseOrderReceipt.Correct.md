# PurchaseOrderReceipt.Correct

> Chapter: Chapter 12 Public Interfaces for Purchase
>
> Group: Public Interfaces for PurchaseOrderReceipt
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 477-478

```baan
DLL:   tdextpurapi
This function is available from 2026.12 (KB3698295).
Syntax: long PurchaseOrderReceipt.Correct(
domain  tcorno           iPurchaseOrder,
domain  tcpono           iPurchaseOrderLine,
domain  tcpono           iPurchaseOrderLineSequence,
domain  tcpono           iReceiptSequence,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function corrects the receipt of a confirmed purchase receipt
line for a non-warehouse item.
The receipt line must exist, must be confirmed, and must belong to a
purchase order line without a warehouse.
Received quantity tolerances are checked before correcting the purchase
receipt line. This can result in a warning message that is put on the
message stack. This check does not result in an error that will stop
the process.
This function does not start the execution of automatic order steps.
Separate Public Interfaces can be used to start automatic order steps
if necessary: 'PurchaseOrderLine.ConfirmPotentialBackorder' and
'PurchaseOrder.StartAutomaticProcessing'.
Pre:    Caller must set retry-point
Post:   Caller must commit/abort transaction
Input:  iPurchaseOrder                  - Purchase Order (Mandatory)
iPurchaseOrderLine              - Purchase Order Line (Mandatory)
iPurchaseOrderLineSequence      - Purchase Order Line Sequence (Mandatory)
iReceiptSequence                - Purchase Order Line Receipt Sequence
(Mandatory)
iProcessingOptionSet            - Processing Option Set (Mandatory).
A Processing Option Set can be created
via a call to
ProcessingOptionSet.Create()
in DLL tcextextapi. After the call the
option set can be deleted by calling
ProcessingOptionSet.Delete()
Processing Options have a direct relationship with the form fields on
session "Correct Purchase Receipt" (tdpur4106s100) and are not explained in
further detail here. Please refer to the session help for additional information.
Any options that are not supplied as a Processing Option are defaulted according
to the session logic.
Processing Options that are set while a required Implemented Software Component
is not active are ignored.
Supported Processing Options and the defaults:
NAME                                            TYPE            DEFAULT
ReceivedQuantity                                domain tcqrd1   current value
Corrected received quantity in
inventory unit. This is the new
total received quantity.
PackingSlipQuantity                             domain tcqrd1   current value
Corrected packing slip quantity in
inventory unit. This is the new
total packing slip quantity.
FinalReceipt                                    domain tcyesno  current value
Yes: The receipt is finalized
No:  The receipt is not finalized
Weight                                          domain tcwght   current value
Only applicable when Freight Management
is implemented and it concerns Direct
Delivery.
WeightUnit                                      domain tccuni   current value
Only applicable when Freight Management
is implemented and it concerns Direct
Delivery.
ContinueIfPackingSlipEmptyForSelfBilledOrder    domain tcyesno  tcyesno.yes
Continue if the Packing Slip Number
is empty for a Self-billed Order.
Output: oExceptionMessage               - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID                    - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                               - Receipt is corrected
<> 0                            - An error occurred
```
