# Machines.StartOverview

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for Machine
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 857-858

```baan
DLL:   tiextrouapi
This function is available from 2026.12 (KB3685997).
Syntax: long Machines.StartOverview(
long             iStartMode,
domain  tcmcs.st30       iStartFilter,
long             iSessionIndex,
const           string           iQueryExtend(),
domain  tirou.mcno       iMachine,
domain  tccwoc           iWorkCenter,
domain  tcsite           iSite,
ref     domain  tirou.mcno       oMachine,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function starts the session Machines (tirou0102m000) in
overview mode. Use this session to view and maintain the
Machines (Machine Types).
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
iStartFilter            Not used.
iSessionIndex           1 - The session will start with the
first session index:
Machine
2 - The session will start with the
second session index:
Work Center, Machine
3 - The session will start with the
third session index:
Site, Work Center, Machine
Third session index is only possible
when Job Shop by Site is active.
iQueryExtend            A specific query to be used when zooming
to this session.
Primary Key fields:
iMachine                Machine
iWorkCenter             Work Center
iSite                   Site (Mandatory if iSessionIndex = 3)
Output: Variables below contain the values of the selected record.
They are only filled if iStartMode is MODAL and 1 record has
been selected.
oMachine                Machine
oExceptionMessage       The last message if any message is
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
