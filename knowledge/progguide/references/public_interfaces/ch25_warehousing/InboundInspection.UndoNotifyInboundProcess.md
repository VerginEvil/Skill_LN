# InboundInspection.UndoNotifyInboundProcess

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for InboundInspection
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1116-1116

```baan
DLL:   whextinhapi
This function is available from 2026.12 (KB3708204).
Syntax: long InboundInspection.UndoNotifyInboundProcess(
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This public interface will undo the notification that was done
for the automatic inbound process of inspections.
Pre:    N.a.
Post:   N.a.
Input:  N.a.
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0: OK, <> 0: Error
```
