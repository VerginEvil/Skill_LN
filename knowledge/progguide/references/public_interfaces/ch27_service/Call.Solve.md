# Call.Solve

> Chapter: Chapter 27 Public Interfaces for Service
>
> Group: Public Interfaces for Call
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1413-1415

```baan
DLL:   tsextclmapi
This function is available from 2026.11 (KB3699294).
Syntax: long Call.Solve(
domain  tcorno           iCall,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function sets a Call to status Solved.
Solving a Call via this Public Interface is only allowed when
it is not related to another entity, like for example a
Service Order. When it is related to another entity, solving
the Call is initiated by that entity.
Pre:    A db.retry.point() must have been specified.
Post:   An abort.transaction() or commit.transaction() must be executed.
Input:
iCall
Call Number: Mandatory
iProcessingOptionSet
Processing Option Set: a processing option
set number, referring to a processing option set
containing at least one valid option.
A Processing Option Set can be created by calling
ProcessingOptionSet.Create() in the tcextextapi DLL.
After use, the option set can be deleted by calling
ProcessingOptionSet.Delete().
Not Mandatory.
NAME                    TYPE                    DEFAULT
================================================================
SolveWhenLinkedToFCO    domain  tcyesno         tcyesno.no
When Call is linked to Field Change Order, but not yet
to a Field Change Order Line, the link to the FCO
is removed when this argument is passed as Yes.
SolveWhenCallIsWaiting
domain  tcyesno         tcyesno.yes
When Call is Waiting, it will not be set to Solved
when this argument is passed as No.
ReportedProblem         domain  tsclm.cprl      ""
Reported Problem; when this option is filled, the
reported problem on the Call will be overwritten.
ExpectedProblem         domain  tsclm.cprl      ""
Expected Problem; when this option is filled, the
expected problem on the Call will be overwritten.
ExpectedSolution        domain  tsclm.cstn      ""
Expected Solution; when this option is filled, the
expected solution on the Call will be overwritten.
ActualProblem           domain  tsclm.cprl      ""
Actual Problem; when this option is filled, the
actual problem on the Call will be overwritten.
ActualSolution          domain  tsclm.cstn      ""
Actual Solution; when this option is filled, the
actual Solution on the Call will be overwritten.
SolutionDate            domain  tsmdm.pldt      utc.num()
Solution Date
ActivityTaken           domain  tsacm.cact      ""
Activity taken
ProblemText             domain  tsmdm.text      0
Problem Text
SolutionText            domain  tsmdm.text      0
Solution Text
Output:
oExceptionMessage
The last message if any message is found. If more than
one message is given, these are present in the
oExceptionID.
When during solving the Call is blocked, this argument
is filled with the message Call is blocked, but the
return value is 0 to force a commit transaction.
oExceptionID
An ID that refers to the exception information. Use the
functions in Exception to get all relevant information.
Return: 0               - No error; or Call is blocked.
<> 0            - An error occurred.
```
