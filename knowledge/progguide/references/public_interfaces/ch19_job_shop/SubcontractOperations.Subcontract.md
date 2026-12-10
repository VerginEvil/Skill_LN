# SubcontractOperations.Subcontract

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for SubcontractOperation
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 859-859

```baan
DLL:   tiextsfcapi
This function is available from 2026.12 (KB3696613).
Syntax: long SubcontractOperations.Subcontract(
domain  tcsite           iProductionSite,
domain  tcpdno           iProductionOrder,
domain  tcopno           iOperation,
domain  tcsite           iSubcontractorSite,
domain  tccom.bpid       iSubcontractor,
domain  tccwoc           iWorkCenter,
domain  tcmcno           iMachine,
domain  tcabhe           iRateFactor,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl: This Public Interface subcontracts a specific operation on a
production order. It replaces the current work center and machine
with the specified subcontracting work center, subcontractor, site,
and rate factor. The caller is responsible for selecting which
production orders and operations to subcontract.
This can be based on Operation (Work Center, Machine Type etc.),
Order (Product, Status etc.) or combinations. This function
processes one operation per call.
Transaction management is handled within the function.
Pre:  None
Post: None
Input:  iProductionSite         - Production Site (Mandatory)
Must match the production order's site.
iProductionOrder        - Production Order (Mandatory).
iOperation              - Operation number (Mandatory).
iSubcontractorSite      - Subcontractor Site (Mandatory).
iSubcontractor          - Subcontractor / Business Partner
(Mandatory).
iWorkCenter             - Subcontracting Work Center (Mandatory)
Must be of type subcontracting.
iMachine                - Machine.
iRateFactor             - Subcontracting Rate Factor (Mandatory)
Must be > 0.
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - When the operation is successfully
Subcontracted.
<> 0                    - otherwise.
```
