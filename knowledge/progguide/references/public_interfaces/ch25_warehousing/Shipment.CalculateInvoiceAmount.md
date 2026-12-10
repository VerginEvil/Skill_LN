# Shipment.CalculateInvoiceAmount

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for Shipment
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1180-1180

```baan
DLL:   whextinhapi
This function is available from 2026.12 (KB3710473).
Syntax: long Shipment.CalculateInvoiceAmount(
domain  whinh.shpm       iShipment,
ref     domain  tcamnt           oInvoiceAmount,
ref     domain  tcccur           oInvoiceCurrency,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface returns the invoice amount to be
collected for cash on delivery of the given shipment, together
with its currency. The amount is identical to the one
calculated by the standard cash on delivery functionality for
the Bill of Lading and Delivery Notes.
When the shipment is not cash on delivery, the amount is 0 and
the currency is empty.
Pre:    N.a.
Post:   N.a.
Input:  iShipment - The shipment for which the cash on delivery
invoice amount is calculated; Mandatory
Output: oInvoiceAmount          - The invoice amount to be collected for
cash on delivery.
oInvoiceCurrency        - The currency of the invoice amount.
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0 - The invoice amount has been calculated successfully.
<> 0 - Error.
```
