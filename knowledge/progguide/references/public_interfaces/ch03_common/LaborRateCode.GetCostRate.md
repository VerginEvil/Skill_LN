# LaborRateCode.GetCostRate

> Chapter: Chapter 3 Public Interfaces for Common
>
> Group: Public Interfaces for LaborRateCode
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 151-152

```baan
DLL:   tcextpplapi
This function is available from 2027.01 (KB3697489).
Syntax: long LaborRateCode.GetCostRate(
domain  tcppl.clrt       iLaborRateCode,
domain  tccono           iContract,
domain  tccnln           iContractLine,
domain  tccom.bpid       iBusinessPartner,
domain  tccprj           iProject,
domain  tcdate           iAsOnDate,
ref     domain  tcppl.rate       oCostRate,
ref     domain  tcccur           oCostRateCurrency,
ref     domain  tccuni           oTimeUnit,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function reads the cost rate for the given Labor Rate Code,
Contract/Contract Line, Business Partner, Project and Date.
The cost rate is returned in the transaction currency.
Also the time unit of the Labor Rate is returned.
Pre:    -
Post:   -
Input:  iLaborRateCode          - Labor Rate Code: Mandatory
iContract               - Contract
iContractLine           - Contract Line
iBusinessPartner        - Business Partner
iProject                - Project
iAsOnDate               - Date for which the rates are
required. If the value is zero then
the current date is taken as the
default and the effective rate for
the current date is read.
Output: oCostRate               - Cost rate in the transaction currency
oCostRateCurrency       - Transaction currency in which the
cost rate is defined
oTimeUnit               - Time unit of the Labor Rate code
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Data read
<> 0                    - An error occurred
```
