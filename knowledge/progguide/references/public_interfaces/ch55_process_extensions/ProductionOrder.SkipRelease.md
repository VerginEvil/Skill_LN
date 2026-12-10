# ProductionOrder.SkipRelease

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for ProductionOrder
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2234-2235

```baan
Skips certain Production Orders when releasing a range of Production Orders.
This process extension is available from 2026.11 (KB3663418).
Technical information for this process extension:
Usage:        Process Extension "ProductionOrder.SkipRelease" can be used to skip
certain Production Orders when releasing a range of Production Orders.
The extender can optionally set a reason message via o.reason output
variable. If no reason is set, a default message "Order skipped by
extension" will be shown.
Sessions where this Process Extension can be implemented:
-Release Production Orders (tisfc0204m000)
Fields that are available to be used in this Process Extension:
-All fields of table: Production Orders (tisfc001)
Pseudocode:
Below you can find an example.
Hook: Declarations
table ttisfc001
Hook: ext.skip.with.reason
function extern boolean ext.skip.with.reason(ref string o.reason)
{
if <condition on tisfc001 = true> then
o.reason = "Production Order release skipped because ..."
return(true)
endif
return (false)
}
```
