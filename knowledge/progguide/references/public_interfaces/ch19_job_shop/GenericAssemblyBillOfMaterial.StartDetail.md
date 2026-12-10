# GenericAssemblyBillOfMaterial.StartDetail

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for GenericAssemblyBillOfMaterial
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 849-849

```baan
DLL:   tiextpcfapi
This function is available from 2026.11 (KB3684748).
Syntax: long GenericAssemblyBillOfMaterial.StartDetail(
long             iStartMode,
domain  tcsite           iSite,
domain  tcitem           iProduct,
domain  tibmrv           iVersion,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface starts the session Generic Assembly BOM
(tipcf3117m000) in detail mode. Use this session to view and
maintain the Generic Assembly Bills of Material.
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
iSite                   - Site (Mandatory) - If this value is
entered then the Site must exist in
Sites.
iProduct                - Product (Mandatory) - If this value is
entered then the Product must exist in
Items -  Production.
iVersion                - Version of the Product (Mandatory).
Output: oExceptionMessage       - The last error message found during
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
