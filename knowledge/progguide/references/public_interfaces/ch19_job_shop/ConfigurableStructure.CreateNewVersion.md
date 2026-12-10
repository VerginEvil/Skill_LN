# ConfigurableStructure.CreateNewVersion

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for ConfigurableStructure
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 831-831

```baan
DLL:   tiextpcfapi
This function is available from 2026.11 (KB3685729).
Syntax: long ConfigurableStructure.CreateNewVersion(
domain  tcitem           iProduct,
domain  tibmrv           iVersion,
ref     domain  tibmrv           oNewVersion,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface creates a new version of the Configurable
Structure BOM for a given product and version. It is the
non-interactive equivalent of the "New Version" action in
session Configurable Structures (tipcf3150m000).
Pre:    A db.retry.point should be set.
Post:   Commit or abort the transaction.
Input:  iProduct                - Product (Mandatory)
iVersion                - Version from which to create the new
version (Mandatory).
Output: oNewVersion             - The newly created version.
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Success.
<> 0                    - Error occurred during creation of new
version.
```
