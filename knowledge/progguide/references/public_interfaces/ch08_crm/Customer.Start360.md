# Customer.Start360

> Chapter: Chapter 8 Public Interfaces for CRM
>
> Group: Public Interfaces for Customer
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 277-278

```baan
DLL:   tdextsmiapi
This function is available from 2026.12 (KB3705830).
Syntax: long Customer.Start360(
long             iStartMode,
domain  tcmcs.st30       iStartFilter,
long             iSessionIndex,
const           string           iQueryExtend(),
domain  tcyesno          iSetFilterField,
domain  tcemno           iAccountManager,
domain  tccom.bpid       iBusinessPartner,
domain  tcseak           iSearchKey mb,
domain  tccom.bpid       iParentBusinessPartner,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function starts the session Customer 360 (tdsmi1500m000).
Input:  iStartMode
Specifies the start mode for the session.
Possible values are:
MODAL -         The parent session is blocked until the
child session exits, the session will be
started as a zoom session.
MODELESS -      Parent and child are parallel
sessions that can be manipulated
simultaneously.
iStartFilter
Not Used
iSessionIndex
Specifies the session-index that is to be used.
Supported values:
1: sort by Business Partner
2: sort by Search Key, Business Partner
3: sort by Parent Business Partner, Business Partner
iQueryExtend
A specific query to be used when zooming to this session.
iSetFilterField:
Used to set a filter on the Customer for an Account Manager.
Possible values are:
Yes:    A filter on the customer for an account manager
can be applied.
No:     No filter for an account manager will be applied.
Empty:  If not set, the saved session default will be
used and applied for this filter field.
iAccountManager:
The Account Manager to be used with iSetFilterField.
iBusinessPartner
Business Partner
iSearchKey
Search Key
iParentBusinessPartner
Parent Business Partner
Output: oExceptionMessage       The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       Session started
<> 0                    An error occurred
```
