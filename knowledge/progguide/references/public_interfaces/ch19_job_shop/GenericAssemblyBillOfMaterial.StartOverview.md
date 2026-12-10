# GenericAssemblyBillOfMaterial.StartOverview

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for GenericAssemblyBillOfMaterial
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 851-852

```baan
DLL:   tiextpcfapi
This function is available from 2026.11 (KB3684748).
Syntax: long GenericAssemblyBillOfMaterial.StartOverview(
long             iStartMode,
domain  tcmcs.st30       iStartFilter,
long             iSessionIndex,
const           string           iQueryExtend(),
domain  tcsite           iSite,
domain  tcitem           iProduct,
domain  tibmrv           iVersion,
ref     domain  tcsite           oSite,
ref     domain  tcitem           oProduct,
ref     domain  tibmrv           oVersion,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface starts the session Generic Assembly BOM
(tipcf3117m000) in overview mode. Use this session to view and
maintain the Generic Assembly Bills of Material
(Version Controlled).
Note that the session can only be started if the parameter
'Configurations by Site' is 'In Preparation' or 'Active'.
Pre:    NA
Post:   NA
Input:  iStartMode -
Specifies the start mode for the session.
Possible values are:
MODAL           - The parent session is blocked until
the child session exits. The session
will be started as a zoom session.
MODELESS        - Parent and child are parallel sessions
that can be manipulated
simultaneously.
iStartFilter -
Specifies the filter mode for the records displayed when
the session starts. If not filled or any other value
shows effective records (default).
Possible values are:
showAll         - Shows all records.
showEffective   - Shows effective records(Default)
iSessionIndex           - Session index used to identify the
instance of the session to be started.
Only value 1 is accepted. Any other
value will result in an error and the
session will not be started.
iQueryExtend            - A specific query to be used when
zooming to this session.
iSite                   - Site (Mandatory). If this value is
entered then the Site must exist in
Sites.
iProduct                - Product (Optional). If this value is
entered then the Product must exist in
Items -  Production.
iVersion                - Version of the Product(Optional)
Output: Variables below contain the values of the selected record. They
are only filled if iStartMode is MODAL and 1 record has been
selected.
oSite                   - Site
oProduct                - Product
oVersion                - Version
oExceptionMessage       - The last error message found during
the execution of public interface. If
multiple error messages are found, by
using "oExceptionID", messages can be
retrieved.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Session started
<> 0                    - Otherwise
```
