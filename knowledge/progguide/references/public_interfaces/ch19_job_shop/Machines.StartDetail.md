# Machines.StartDetail

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for Machine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 857-857

```baan
DLL:   tiextrouapi
This function is available from 2026.12 (KB3685997).
Syntax: long Machines.StartDetail(
long             iStartMode,
domain  tirou.mcno       iMachine,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function starts the session Machines (tirou0102m000) in
detail mode with the given key (Machine). Use this session to
view and maintain the Machines (Machine Types).
Pre:    N.A.
Post:   N.A.
Input:  iStartMode
Specifies the start mode for the session.
Possible values are:
MODAL -         The parent session is blocked until the
child session exits, the session will be
started as a zoom session.
MODELESS -      Parent and child are parallel
sessions that can be manipulated
simultaneously.
Primary Key fields:
iMachine                Machine (Mandatory)
Output: oExceptionMessage       The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       Session started.
<> 0                    Otherwise.
```
