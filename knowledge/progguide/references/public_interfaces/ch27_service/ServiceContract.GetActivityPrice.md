# ServiceContract.GetActivityPrice

> Chapter: Chapter 27 Public Interfaces for Service
>
> Group: Public Interfaces for ServiceContract
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1439-1440

```baan
DLL:   tsextctmapi
This function is available from 2026.11 (KB3697621).
Syntax: long ServiceContract.GetActivityPrice(
domain  tsbsc.clst       iInstallationGroup,
domain  tcitem           iItem,
domain  tcibd.sern       iSerialNumber,
domain  tccom.bpid       iSoldToBusinessPartner,
domain  tccwoc           iServiceOffice,
domain  tsmdm.trdt       iCoverageTime,
domain  tsacm.cact       iReferenceActivity,
ref     domain  tcorno           oContract,
ref     domain  tsctm.cchn       oContractChange,
ref     domain  tsmdm.seqn       oConfigurationLine,
ref             boolean          oFixedPriceFound,
ref     domain  tcpric           oSalesPrice,
ref     domain  tcccur           oSalesPriceCurrency,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl.:  This function retrieves the fixed activity price from a
Service Contract for the given configuration.
The function searches for an active Service Contract that
covers the specified configuration (Installation Group,
Item, and/or Serial Number) for the given Sold-to Business
Partner, Service Office, and Coverage Time, and returns
the fixed sales price defined for the Reference Activity
on the matching Fixed Price Term.
Pre:    Installation Group, Item or Serial must be provided.
If only Item is provided, a Business Partner must be provided as
well.
Post:   -
Input:  iInstallationGroup
Installation Group of the configuration.
Not mandatory.
iItem
Item code of the configuration.
Not mandatory.
iSerialNumber
Serial Number of the configuration.
Not mandatory.
iSoldToBusinessPartner
Sold-to Business Partner.
Not mandatory.
iServiceOffice
Service Office.
Not mandatory.
iCoverageTime
The date at which the contract must be active.
Mandatory.
iReferenceActivity
The Reference Activity for which the fixed price
must be retrieved. When no reference activity is passed
a search is done for a fixed price term defined for
Price Level 'Any Activity'.
Not Mandatory.
Output: oContract
The Service Contract on which the fixed price
was found.
oContractChange
The Contract Change on which the fixed price
was found.
oConfigurationLine
The Configuration Line on which the fixed price
was found.
oFixedPriceFound
True if a fixed price was found for the given
Reference Activity; False if not.
oSalesPrice
The fixed sales price.
oSalesPriceCurrency
The currency of the fixed sales price.
oExceptionMessage
The last message if any message is found. If more
than one message is given, these are present in the
oExceptionID.
oExceptionID
An ID that refers to the exception information. Use
the functions in Exception to get all relevant
information.
Return: 0       - No error.
<> 0    - Error occurred.
```
