# ProjectControl.BuildActual

> Chapter: Chapter 33 Public Interfaces for Project
>
> Group: Public Interfaces for ProjectControl
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1805-1806

```baan
DLL:   tpextppcapi
This function is available from 2026.11 (KB3676569).
Syntax: long ProjectControl.BuildActual(
domain  tccprj           iProject,
domain  tcccp.yrno       iYear,
domain  tcccp.peri       iPeriod,
domain  tppdm.yeno       iNetChangeRun,
domain  tcyesno          iIncludeOverhead,
domain  tcyesno          iUseCostDetailsOfDeliverables,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function executes the Build Actual Cost Control process
for a single project without starting the session UI.
The process builds actual cost control data for the given
project and period. The period must be valid for the cost
control period type defined in PPC parameters (tpppc000.cptc).
This function offers similar functionality as session
Build Actual Cost Control (tpppc4803m000).
Be aware that transaction management is handled within this
function. The caller does not need to commit or abort.
No db.retry.point() is required from the caller.
Pre:    No db.retry.point() is required from the caller.
Transaction handling (db.retry.point, commit and abort) is
fully managed internally. The caller does not need to
commit or abort.
Post:   Actual cost control data is built for the given project
and period.
Input:  iProject        - Project: Mandatory
iYear           - Year for Actual Cost Control: Mandatory
iPeriod         - Period for Actual Cost Control: Mandatory
iNetChangeRun   - Net Change Run
(tppdm.yeno.yes / tppdm.yeno.no)
iIncludeOverhead - Include Overhead
(tcyesno.yes / tcyesno.no)
iUseCostDetailsOfDeliverables - Use Cost Details of
Deliverables
(tcyesno.yes / tcyesno.no)
Output:
oExceptionMessage-      The error message if the return value is
not equal to 0. A warning or informational
message if filled and the return value is 0.
oExceptionID    -       An ID that refers to all error information.
Use the functions in Exception to get all
relevant information.
Return: 0               - Process completed successfully.
Unequal to 0    - Error occurred.
```
