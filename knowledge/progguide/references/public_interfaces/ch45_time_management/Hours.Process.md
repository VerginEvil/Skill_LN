# Hours.Process

> Chapter: Chapter 45 Public Interfaces for Time Management
>
> Group: Public Interfaces for Hours
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1970-1973

```baan
DLL:   bpexttmmapi
This function is available from 2026.12 (KB3681182).
Syntax: long Hours.Process(
domain  bptmm.type       iTransactionType,
domain  tcemno           iEmployee,
domain  tcccp.yrno       iYear,
domain  tcccp.peri       iPeriod,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function processes hours.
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
LaborTypeFrom                   domain  tccckow         minimum value
LaborTypeTo                     domain  tccckow         maximum value
HourTypeFrom                    domain  tcckoh          minimum value
HourTypeTo                      domain  tcckoh          maximum value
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
GeneralTaskFrom                 domain  bpmdm.ceat      minimum value
GeneralTaskTo                   domain  bpmdm.ceat      maximum value
GeneralTaskTypeFrom             domain  bpckot          minimum value
GeneralTaskTypeTo               domain  bpckot          maximum value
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
ProjectTaskFrom                 domain  bptmm.ccun      minimum value
ProjectTaskTo                   domain  bptmm.ccun      maximum value
ProjectCostComponentFrom        domain  tccpcp          minimum value
ProjectCostComponentTo          domain  tccpcp          maximum value
ProjectPCSFrom                  domain  tccprj          minimum value
ProjectPCSTo                    domain  tccprj          maximum value
ProjectPCSActivityFrom          domain  tccact          minimum value
ProjectPCSActivityTo            domain  tccact          maximum value
ProjectPCSTaskFrom              domain  tctano          minimum value
ProjectPCSTaskTo                domain  tctano          maximum value
ProjectPCSWorkCenterFrom        domain  tccwoc          minimum value
ProjectPCSWorkCenterTo          domain  tccwoc          maximum value
ProjectPCSMachineFrom           domain  bptmm.mcno      minimum value
ProjectPCSMachineTo             domain  bptmm.mcno      maximum value
ProductionOrderFrom             domain  tcorno          minimum value
ProductionOrderTo               domain  tcorno          maximum value
ProductionOperationFrom         domain  tcopno          minimum value
ProductionOperationTo           domain  tcopno          maximum value
ProductionTaskFrom              domain  tctano          minimum value
ProductionTaskTo                domain  tctano          maximum value
ProductionMachineFrom           domain  bptmm.mcno      minimum value
ProductionMachineTo             domain  bptmm.mcno      maximum value
ProductionWorkCenterFrom        domain  tccwoc          minimum value
ProductionWorkCenterTo          domain  tccwoc          maximum value
ProductionProjectPCSFrom        domain  tccprj          minimum value
ProductionProjectPCSTo          domain  tccprj          maximum value
ProductionActivityFrom          domain  tccact          minimum value
ProductionActivityTo            domain  tccact          maximum value
AssemblyOrderFrom               domain  tcorno          minimum value
AssemblyOrderTo                 domain  tcorno          maximum value
AssemblyLineFrom                domain  bpasln          minimum value
AssemblyLineTo                  domain  bpasln          maximum value
AssemblyLineStationFrom         domain  tccwoc          minimum value
AssemblyLineStationTo           domain  tccwoc          maximum value
WorkCellFrom                    domain  tccwoc          minimum value
WorkCellTo                      domain  tccwoc          maximum value
WorkCellCostDocumentFrom        domain  tcorno          minimum value
WorkCellCostDocumentTo          domain  tcorno          maximum value
WorkCellShiftIDFrom             domain  tcccp.shfi      minimum value
WorkCellShiftIDTo               domain  tcccp.shfi      maximum value
WorkCellHoursTypeFrom           domain  tchrtp          minimum value
WorkCellHoursTypeTo             domain  tchrtp          maximum value
ServiceOrderFrom                domain  tcorno          minimum value
ServiceOrderTo                  domain  tcorno          maximum value
ServiceCostTypeFrom             domain  bptmm.serl      minimum value
ServiceCostTypeTo               domain  bptmm.serl      maximum value
ServiceActivityLineFrom         domain  tsmdm.acln      minimum value
ServiceActivityLineTo           domain  tsmdm.acln      maximum value
ServiceLaborLineFrom            domain  tcpono          minimum value
ServiceLaborLineTo              domain  tcpono          maximum value
ServiceTravelLineFrom           domain  tcpono          minimum value
ServiceTravelLineTo             domain  tcpono          maximum value
ServiceTaskFrom                 domain  bpmdm.stsk      minimum value
ServiceTaskTo                   domain  bpmdm.stsk      maximum value
ServiceDepartmentFrom           domain  tccwoc          minimum value
ServiceDepartmentTo             domain  tccwoc          maximum value
ServiceCostComponentFrom        domain  tccpcp          minimum value
ServiceCostComponentTo          domain  tccpcp          maximum value
WorkOrderFrom                   domain  tcorno          minimum value
WorkOrderTo                     domain  tcorno          maximum value
WorkActivityLineFrom            domain  tsmdm.acln      minimum value
WorkActivityLineTo              domain  tsmdm.acln      maximum value
WorkLaborLineFrom               domain  tcpono          minimum value
WorkLaborLineTo                 domain  tcpono          maximum value
WorkReferenceActivityFrom       domain  bptmm.refa      minimum value
WorkReferenceActivityTo         domain  bptmm.refa      maximum value
WorkTaskFrom                    domain  bpmdm.stsk      minimum value
WorkTaskTo                      domain  bpmdm.stsk      maximum value
WorkDepartmentFrom              domain  tccwoc          minimum value
WorkDepartmentTo                domain  tccwoc          maximum value
WorkCostComponentFrom           domain  tccpcp          minimum value
WorkCostComponentTo             domain  tccpcp          maximum value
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
