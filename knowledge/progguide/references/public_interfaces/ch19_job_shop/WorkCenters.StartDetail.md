# WorkCenters.StartDetail

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for WorkCenter
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 822-823

```baan
DLL:   tiextrouapi
This function is available from 2026.11 (KB3686127).
Syntax: long WorkCenters.StartDetail(
long             iStartMode,
domain  tcsite           iSite,
domain  tccwoc           iWorkCenter,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface starts the session Work Centers
(tirou0101m000) in Detail mode. Use this session to
view and maintain the Work Centers. When Job Shop by Site is
active, the session Work Centers (tirou0601m000) is started
instead.
Input:  iStartMode
Specifies the start mode for the session.
Possible values are:
MODAL -         The parent session is blocked until the
child session exits. The session will be
started as a zoom session.
MODELESS -      Parent and child are parallel
sessions that can be manipulated
simultaneously.
iSite                   Site (Mandatory when Job Shop by Site is
active)
iWorkCenter             WorkCenter (Mandatory)
Output: oExceptionMessage       The last message if any message is
found. If more than one message is
found, these are present in the
oExceptionID.
oExceptionID            An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       Session started.
<> 0                    Otherwise.
```
