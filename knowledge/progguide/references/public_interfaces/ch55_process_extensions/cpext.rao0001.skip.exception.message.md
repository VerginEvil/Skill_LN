# cpext.rao0001.skip.exception.message

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for OrderPlanning
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2179-2180

```baan
Syntax: long cpext.rao0001.skip.exception.message(
domain  tcncmp           i.company,
domain  tcemno           i.planner,
domain  cpcom.plnc       i.scenario,
domain  cpcom.plvl       i.plan.level,
domain  cpitem           i.plan.item,
domain  cporno           i.order,
domain  tcponl           i.position,
domain  tckoor           i.order.type,
domain  cpcom.date       i.order.date,
domain  cpcom.quan       i.quantity,
domain  cprao.sign       i.exception.message.type,
ref             boolean          o.skip.exception )
Usage:        Expl:   This method is called before an order-related exception
message is generated. Set o.skip.exception to true
to suppress the exception message, false to allow it.
Implementation example:
function extern long cpext.rao0001.skip.exception.message(
domain  tcncmp       i.company,
domain  tcemno       i.planner,
domain  cpcom.plnc   i.scenario,
domain  cpcom.plvl   i.plan.level,
domain  cpitem       i.plan.item,
domain  cporno       i.order,
domain  tcponl       i.position,
domain  tckoor       i.order.type,
domain  cpcom.date   i.order.date,
domain  cpcom.quan   i.quantity,
domain  cprao.sign   i.exception.message.type,
ref         boolean      o.skip.exception)
{
|* Look up the purchase order type based on
|* the order type and order number
|* Check the CDF field for "Last Time Buy"
|* If LTB and exception message type is Cancel,
|* Reschedule IN or Reschedule OUT:
|*     o.skip.exception = true
|* else:
|*     o.skip.exception = false
o.skip.exception = false
return(0)
}
Pre:    N.A.
Post:   N.A.
Input:  i.company              - Company
i.planner              - Planner
i.scenario             - Scenario
i.plan.level           - Plan Level
i.plan.item            - Plan Item
i.order                - Order number
i.position             - Position number
i.order.type           - Order type
i.order.date           - Order Date / Reference Date
i.quantity             - Quantity
i.exception.message.type
- Exception Message Type
(e.g., cprao.sign.cancel,
cprao.sign.reschedule.in,
cprao.sign.reschedule.out)
Output: o.skip.exception       - true:  Skip the exception message
false: Allow the exception message
(default behavior)
Return: 0                      - Success
```
