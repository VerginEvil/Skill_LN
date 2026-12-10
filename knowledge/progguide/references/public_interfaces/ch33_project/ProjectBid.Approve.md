# ProjectBid.Approve

> Chapter: Chapter 33 Public Interfaces for Project
>
> Group: Public Interfaces for ProjectBid
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1746-1747

```baan
DLL:   tpextestapi
This function is available from 2026.11 (KB3699891).
Syntax: long ProjectBid.Approve(
domain  tccprj           iProject,
domain  tpest.vers       iVersion,
domain  tpest.bnum       iBidNumber,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function approves the specified Project Bid.
The following validations are performed before approval and
each will fail the request (DALHOOKERROR) if not satisfied:
- The Bid must exist for the given Project, Version and Bid
Number.
- The Bid must not already be approved.
- The Bid must not be expired.
- The user must be authorized to use the given Project
(project security). Approval is refused when permission is
not granted.
If an electronic signature is required for the Bid Approve
document, a signature request is raised. When signing is
mandatory and unsuccessful, the approval is refused and the
Bid is not approved.
Pre:    Caller must set retry-point.
Post:   Caller must commit/abort transaction.
Input:  iProject                - Project: Mandatory
iVersion                - Version: Mandatory
iBidNumber              - Bid Number: Mandatory
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Project Bid is approved
<> 0                    - Project Bid is not approved
```
