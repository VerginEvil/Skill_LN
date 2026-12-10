# Expense.Process

> Chapter: Chapter 45 Public Interfaces for Time Management
>
> Group: Public Interfaces for Expense
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1973-1975

```baan
DLL:   bpexttmmapi
This function is available from 2026.12 (KB3681182).
Syntax: long Expense.Process(
domain  bptmm.type       iTransactionType,
domain  tcemno           iEmployee,
domain  tcccp.yrno       iYear,
domain  tcccp.peri       iPeriod,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function processes expenses.
Input:  iTransactionType        - Hours Transaction Type: Mandatory
iEmployee               - Employee: Mandatory
iYear                   - Year: Mandatory
iPeriod                 - Period: Mandatory
iProcessingOptionSet    - A Processing Option Set
can be created via a call to
ProcessingOptionSet.Create().
Options which are not available as Processing Options will get
defaulted with the value in column DEFAULT below.
Processing Options that are set while a required Implemented
Software Component is not available are ignored.
Explanation about setting of defaults:
Minimum Value:  Minimum value of domain is taken as default value.
Maximum Value:  Maximum value of domain is taken as default value.
NAME                            TYPE                    DEFAULT
EmployeeFrom                    domain  tcemno          iEmployee
EmployeeTo                      domain  tcemno          iEmployee
YearFrom                        domain  tcccp.yrno      iYear
YearTo                          domain  tcccp.yrno      iYear
PeriodFrom                      domain  tcccp.peri      iPeriod
PeriodTo                        domain  tcccp.peri      iPeriod
SequenceNumberFrom              domain  bpmdm.serd      minimum value
SequenceNumberTo                domain  bpmdm.serd      maximum value
LineOriginFrom                  domain  bptmm.orig      minimum value
LineOriginTo                    domain  bptmm.orig      maximum value
LogonCodeFrom                   domain  tclogn          minimum value
LogonCodeTo                     domain  tclogn          maximum value
LogisticCompanyFrom             domain  tcncmp          minimum value
LogisticCompanyTo               domain  tcncmp          maximum value
EmployeeTypeFrom                domain  bpmdm.emtp      minimum value
EmployeeTypeTo                  domain  bpmdm.emtp      maximum value
DepartmentTypeFrom              domain  tctypd          minimum value
DepartmentTypeTo                domain  tctypd          maximum value
EmployeeDepartmentFrom          domain  tccwoc          minimum value
EmployeeDepartmentTo            domain  tccwoc          maximum value
TradeGroupFrom                  domain  tcctrg          minimum value
TradeGroupTo                    domain  tcctrg          maximum value
SupervisorFrom                  domain  tcemno          minimum value
SupervisorTo                    domain  tcemno          maximum value
RegistrationDateFrom            domain  bptmm.regd      minimum value
RegistrationDateTo              domain  bptmm.regd      maximum value
TransactionDateFrom             domain  tcdate          minimum value
TransactionDateTo               domain  tcdate          maximum value
GeneralExpenseFrom              domain  bpmdm.expn      minimum value
GeneralExpenseTo                domain  bpmdm.expn      maximum value
GeneralDepartmentFrom           domain  tccwoc          minimum value
GeneralDepartmentTo             domain  tccwoc          maximum value
GeneralCostComponentFrom        domain  tccpcp          minimum value
GeneralCostComponentTo          domain  tccpcp          maximum value
ProjectFrom                     domain  tccprj          minimum value
ProjectTo                       domain  tccprj          maximum value
ProjectElementFrom              domain  bptmm.cspa      minimum value
ProjectElementTo                domain  bptmm.cspa      maximum value
ProjectActivityFrom             domain  tccact          minimum value
ProjectActivityTo               domain  tccact          maximum value
ProjectExtensionFrom            domain  bptmm.cstl      minimum value
ProjectExtensionTo              domain  bptmm.cstl      maximum value
ProjectLaborFrom                domain  bptmm.ccun      minimum value
ProjectLaborTo                  domain  bptmm.ccun      maximum value
ProjectSundryCostFrom           domain  bptmm.ccun      minimum value
ProjectSundryCostTo             domain  bptmm.ccun      maximum value
ProjectCostComponentFrom        domain  tccpcp          minimum value
ProjectCostComponentTo          domain  tccpcp          maximum value
Output: oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - No errors occurred
<> 0                    - Error
```
