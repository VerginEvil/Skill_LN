# ProjectBudget.GenerateControlDataV2

> Chapter: Chapter 33 Public Interfaces for Project
>
> Group: Public Interfaces for ProjectBudget
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1764-1765

```baan
DLL:   tpextptcapi
This function is available from 2026.12 (KB3687370).
Syntax: long ProjectBudget.GenerateControlDataV2(
domain  tccprj           iProject,
domain  tppdm.cspa       iFromElement,
domain  tppdm.cspa       iToElement,
domain  tppdm.cact       iFromActivity,
domain  tppdm.cact       iToActivity,
domain  tpptc.cstl       iFromExtension,
domain  tpptc.cstl       iToExtension,
domain  tppdm.yeno       iNetChange,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This public interface generates the Cost Control and
Proceeding Stage budgets (Control Data) for a single
project, optionally restricted by a range of Elements,
Activities and Extensions. For every processed activity the
status is set to 'Executed' in the Activities by Project
table (tppdm682).
This is version 2 of ProjectBudget.GenerateControlData; the
From/To Element, Activity and Extension arguments have been
added to allow a restricted selection.
Transaction handling is performed inside this public
interface: the processing is committed internally on success
and aborted on error. The caller must therefore NOT set a
retry point and must NOT wrap the call in its own
transaction.
Pre:    None. Do not open a transaction before calling.
Post:   None. The transaction is closed by the public interface.
Input:  iProject                - Project. Mandatory
iFromElement            - From Element. Optional
iToElement              - To Element. Optional
iFromActivity           - From Activity. Optional
iToActivity             - To Activity. Optional
iFromExtension          - From Extension. Optional
iToExtension            - To Extension. Optional
iNetChange              - Net Change. Mandatory
Allowed Values:
tppdm.yeno.yes  - Process only changed records
tppdm.yeno.no   - Process all records
Output:
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Successful
<> 0                    - An error occurred
```
