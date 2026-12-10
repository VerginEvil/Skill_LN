# CycleCountingOrder.PrintList

> Chapter: Chapter 25 Public Interfaces for Warehousing
>
> Group: Public Interfaces for CycleCountingOrder
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 941-942

```baan
DLL:   whextinhapi
This function is available from 2026.11 (KB3702185).
Syntax: long CycleCountingOrder.PrintList(
domain  tcorno           iOrder,
domain  tcsern           iCountNumber,
domain  tcmcs.str15      iDevice,
long             iProcessingOptionSet,
ref             boolean          oDataPrinted,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function prints cycle counting lists.
Be aware that transaction management is handled within this
function.
Pre:    N.a.
Post:   N.a.
Input:  iOrder                  Not Mandatory
iCountNumber            Not Mandatory
iDevice                 Mandatory
iProcessingOptionSet    Optional, if 0, the default options
are applied.
A Processing Option Set can be created
via a call to function
ProcessingOptionSet.Create().
Processing Options have a direct relationship with the form fields
on session Print Cycle Counting List (whinh5400m000) and are not
explained in further detail here.
Please refer to the session help for additional information.
Processing Options that are set while a required Implemented Software
Component is not available are ignored.
Explanation about setting of defaults:
Minimum Value:  Minimum value of domain is taken as default value.
Maximum Value:  Maximum value of domain is taken as default value.
NAME                    TYPE                    DEFAULT
OrderFrom               domain tcorno           Minimum Value
OrderTo                 domain tcorno           Maximum Value
CountNumberFrom         domain tcsern           Minimum Value
CountNumberto           domain tcsern           Maximum Value
WarehouseFrom           domain tccwar           Minimum Value
WarehouseTo             domain tccwar           Maximum Value
EmployeeFrom            domain tcemno           Minimum Value
EmployeeTo              domain tcemno           Maximum Value
OrderDateFrom           domain tcdate           Minimum Value
OrderDateTo             domain tcdate           Maximum Value
PrintAgain              domain tcyesno          tcyesno.no
PrintInventory          domain tcyesno          tcyesno.no
PrintSerial             domain tcyesno          tcyesno.no
PrintTag                domain tcyesno          tcyesno.no
ReportNumber            domain tcmcs.long       6
ReportName              domain tcmcs.str16      Empty String
Possible values of ReportNumber are:
6 - Counting List by Warehouse/Order/Zone/Location
11 - Counting List by Warehouse/Order/Row/Level/Bin
16 - Counting List by Order/Warehouse/Zone/Location
21 - Counting List by Order/Warehouse/Row/Level/Bin
ReportName only needs to filled for customized reports,
otherwise the standard report is used based on the ReportNumber.
ReportName must start with an "r", e.g. "rwhinh540011000"
Output: oDataPrinted    Indicator whether data is printed or not
Return: 0 - Order(s) have been printed successfully.
DALHOOKERROR - Order could not be printed.
```
