# PlanItem.InitializeRollUpdateScenario

> Chapter: Chapter 6 Public Interfaces for Item
>
> Group: Public Interfaces for PlanItem
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 226-227

```baan
DLL:   cpextrpdapi
This function is available from 2026.12 (KB3690472).
Syntax: long PlanItem.InitializeRollUpdateScenario(
domain  tcncmp           iCompany,
domain  cpcom.plnc       iScenario,
domain  cpitem           iPlanItem,
domain  tcmcs.chan       iChannel,
long             iProcessingOptionSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface initializes, rolls, and updates the master
plan scenario for a given plan item. It is the non-interactive
equivalent of the process executed by session
Initialize, Roll, Update Scenario (cprpd4200m000). The function
delegates to the existing cprmp.dll0002.roll.master.plan().
Transaction management is handled within the function.
Pre:    N.A.
Post:   N.A.
Input:  iCompany                - Company. Mandatory.
iScenario               - Planning Scenario. Mandatory.
iPlanItem               - Plan Item. Mandatory.
iChannel                - Channel. Optional.
iProcessingOptionSet    - A Processing Option Set can be created
via a call to
ProcessingOptionSet.Create(). If 0,
then user default/session default
values are applied.
ScenarioStartDate, ScenarioFinishDate, and NumberOfPeriods are derived
from the scenario definition - not passed as input parameters.
NAME                    TYPE            DEFAULT         NOTES
GenerateMasterPlan      domain tcyesno  tcyesno.yes     Generate Master
Plan.
RollMasterPlan          domain tcyesno  tcyesno.yes     Roll Master
Plan.
GenerateRequirements    domain tcyesno  tcyesno.no      Generate
Capacity
Requirements.
UpdateGoodsFlow         domain tcyesno  tcyesno.yes     Update Goods
Flow.
NetChange               domain tcyesno  tcyesno.no      Net Change.
UpdateSignals           domain tcyesno  tcyesno.yes     Update Signals.
DeleteOldMPS            domain tcyesno  tcyesno.no      Delete Old MPS
data.
Output: oExceptionMessage       - The last message, if any message is
found. If more than one message is
given these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Initialize, roll, update of the master
plan scenario is successful.
<> 0                    - Otherwise.
```
