# whext.dll0022.inbound.inspection.overrule.required

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for InboundInspection
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2108-2109

```baan
Syntax: long whext.dll0022.inbound.inspection.overrule.required(
domain  whinh.oorg       i.order.origin,
domain  tcorno           i.order.number,
domain  tcpono           i.order.line,
domain  tcpono           i.order.sequence,
ref             boolean          io.inspection.required )
Usage:        Expl:   Overrules the standard inbound-inspection-required decision
based on custom logic. It is invoked from
whinh.dll3100.inbound.inspection.required ONLY when the standard
logic has decided that an inspection IS required, so it captures
every calling session (inbound advice / receipt / activity
generation, etc.).
The standard decision (always true here) is passed in and out
via io.inspection.required:
set io.inspection.required = false -> skip the inspection
leave unchanged                    -> keep standard decision
(inspection required)
Note: If you execute queries on the standard Infor LN tables,
bind the table fields to local variables to prevent disturbing
the standard flow.
Pre:    N.a.
Post:   N.a.
Input:  i.order.origin          - Order Origin
i.order.number          - Order Number
i.order.line            - Order Line
i.order.sequence        - Order Sequence
io.inspection.required  - standard decision (true/false)
Output: io.inspection.required  - overruled decision
Return: 0: Success / <> 0: Error
```
