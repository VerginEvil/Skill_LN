# ProductionOrder.SkipInitiateInventoryIssue

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for ProductionOrder
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2232-2233

```baan
Skips material lines when Initiating Inventory Issue.
This process extension is available from 2026.11 (KB3692062).
To implement this process extension, you can use the information below:
Usage:        Process Extension ProductionOrder.SkipInitiateInventoryIssue can
be used to skip specific material lines when initiating
inventory issue for production orders.
Sessions where this Process Extension can be implemented:
- Initiate Inventory Issue (tisfc0207m000)
Fields that are available to be used in this Process Extension:
- All fields of table: Estimated Materials (ticst001)
External variables made available to be used in this Process Extension:
proc_ext_skip_initiate_inv_issue_production_order (Production Order) (domain
tcpdno)
proc_ext_skip_initiate_inv_issue_operation (Operation) (domain tcopno)
proc_ext_skip_initiate_inv_issue_position (Position) (domain tcpono)
proc_ext_skip_initiate_inv_issue_material (Material) (domain tcitem)
Typical use case:
Skip material lines that are linked to operations which are NOT
completed (tisfc010.opst <> tisfc.opst.completed), so that only
material for completed operations is issued.
Pseudocode:
Below you can find an example.
Hook: Declarations
table   ticst001
table   tisfc010
table   tisfc001
Hook: ext.skip
function extern boolean ext.skip()
{
domain tisfc.opst operation.status
if proc_ext_skip_initiate_inv_issue_operation = 0 then
|* no operations
return(false)
endif
|* Only process materials linked to completed operations
select tisfc010.opst:operation.status
from   tisfc010
where  tisfc010._index1 =
{:proc_ext_skip_initiate_inv_issue_production_order,
:proc_ext_skip_initiate_inv_issue_operation}
as set with 1 rows
selectdo
if operation.status <> tisfc.opst.completed then
return(true)
endif
endselect
return(false)
}
```
