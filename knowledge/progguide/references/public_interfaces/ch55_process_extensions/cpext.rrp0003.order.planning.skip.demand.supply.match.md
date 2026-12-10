# cpext.rrp0003.order.planning.skip.demand.supply.match

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for OrderPlanning
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2177-2178

```baan
Syntax: long cpext.rrp0003.order.planning.skip.demand.supply.match(
domain  cpcom.plnc       i.scenario,
domain  cpitem           i.demand.plan.item,
domain  tckoor           i.demand.order.type,
domain  cporno           i.demand.order.number,
domain  tcpono           i.demand.order.line.position,
domain  tcpono           i.demand.order.sequence,
domain  tcdate           i.demand.order.date,
domain  cpcom.quan       i.demand.quantity,
domain  cpitem           i.supply.plan.item,
domain  tckoor           i.supply.order.type,
domain  cporno           i.supply.order.number,
domain  tcpono           i.supply.order.line.position,
domain  tcpono           i.supply.order.sequence,
domain  tccom.bpid       i.supply.buy.from.bp,
domain  tcdate           i.supply.order.date,
domain  cpcom.quan       i.supply.quantity,
ref             boolean          o.skip.match,
ref     domain  cpcom.quan       io.matching.quantity )
Usage:        Expl:   This custom process can be called while Generate Order Planning
(cprrp1210m000).
With this Process Extension it is possible to skip demand and
supply transaction matching during the demand netting process
of the order planning for a (plan) item.
Implementation Example:
function extern long
cpext.rrp0003.order.planning.skip.demand.supply.match(
domain  cpcom.plnc      i.scenario,
domain  cpitem          i.demand.plan.item,
...,
ref             boolean         o.skip.match,
ref     domain  cpcom.quan      io.matching.quantity)
{
|* If order.type = Stock and
|* its demand.order.type = MRP Sales
|* then we can skip the demand and
|* change the matching quantity
if      i.supply.order.type = tckoor.stock
and    i.demand.order.type = tckoor.mrp.sls
then
o.skip.match = true
else
io.matching.quantity = 30.0
o.skip.match = false
endif
return(0)
}
Pre:    NA
Post:   NA
Input:
i.scenario                      - Scenario
i.demand.plan.item              - Demand Plan Item
i.demand.order.type             - Demand Transaction Type
i.demand.order.number           - Demand Order Number
i.demand.order.line.position    - Demand Order Position
i.demand.order.sequence         - Demand Order Sequence
i.demand.order.date             - Demand Order Date
i.demand.quantity               - Demand Quantity
i.supply.plan.item              - Supply Plan Item
i.supply.order.type             - Supply Transaction Type
i.supply.order.number           - Supply Order Number
i.supply.order.line.position    - Supply Order Position
i.supply.order.sequence         - Supply Order Sequence
i.supply.buy.from.bp            - Supply Order Buy From BP
i.supply.order.date             - Supply Transaction Date
i.supply.quantity               - Supply Transaction Quantity
Output:
o.skip.match             - false if the demand supply match will
proceed true if the demand supply
match will be skipped
io.matching.quantity     - Supply Transaction Quantity available
for match.
For supply transaction of type stock
(tckoor.stock, which may contain
multiple inventory dates)
it is possible to set
io.matching.quantity
through extension. Modified match is
valid only if it is less than or
equal to the input matching quantity,
else io.matching.quantity value is
ignored.
When o.skip.match is true this
argument  is ignored.
For transactions types other
than Stock, the io.matching.quantity
value is ignored.
Return: 0/DALHOOKERROR
```
