# AssemblyLine.Remix

> Chapter: Chapter 22 Public Interfaces for Assembly
>
> Group: Public Interfaces for AssemblyLine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 897-898

```baan
DLL:   tiextaslapi
This function is available from 2026.11 (KB3651071).
Syntax: long AssemblyLine.Remix(
domain  tiasln           iAssemblyLine,
domain  tiasl.segm       iPivotSegment,
long             iProcessingOptionSet,
ref             boolean          oMixChanged,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   Use this public interface to recalculate line mixes for an
assembly line and planned offline dates. The new mix uses the
existing mix as starting point.
This public interface mirrors the behavior of the session
Remix Line Mix (tiasl3220m000).
Transaction management (retry point, commit/abort) is handled
within this function.
Pre:    There should be no pending logical transaction before calling
this function.
Post:   No need to commit or abort the process; that is handled within
the function.
Input:  iAssemblyLine           Assembly Line (mandatory).
iPivotSegment           Pivot Segment (mandatory).
iProcessingOptionSet    Processing Option Set (optional).
If 0, then user default/session
default values are applied.
A Processing Option Set can be created
via a call to ProcessingOptionSet.Create()
in DLL tcextextapi. After the call the
option set can be deleted by calling
ProcessingOptionSet.Delete().
Processing Options have a direct relationship with the form fields
on session Remix Line Mix (tiasl3220m000) and are not explained
in further detail here. Please refer to the session help for additional
information.
Remix Line Mix options which are not available as Processing
Options will get defaulted in accordance with the session logic.
NAME                        TYPE                DEFAULT
PlannedOfflineDateFrom      domain tiutcd       Current Date
PlannedOfflineDateTo        domain tiutcd       explained below
IncludeBacklogOrders        domain tcyesno      tcyesno.no
RebuildUtilization          domain tcyesno      tcyesno.yes
OrderPriority               domain tiasc.prio   0
ConfirmMix                  domain tcyesno      tcyesno.no
Default values:
PlannedOfflineDateTo -  If PlannedOfflineDateFrom is not 0
then PlannedOfflineDateFrom,
else Current Date.
OrderPriority -         Applicable only if RebuildUtilization
is yes.
Output: oMixChanged             TRUE - Mix was modified.
FALSE - Mix was not modified.
oExceptionMessage       The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       Success. Remix is completed.
<> 0                    Error occurred during Remix process.
```
