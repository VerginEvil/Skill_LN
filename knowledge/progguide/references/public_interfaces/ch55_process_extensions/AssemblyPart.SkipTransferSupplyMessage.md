# AssemblyPart.SkipTransferSupplyMessage

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for AssemblyPart
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2025-2026

```baan
Skips transfer of Assembly Part Supply Messages.
This process extension is available from 2026.12 (KB3651073).
To implement this process extension, you can use the information below:
Usage:        Process Extension AssemblyPart.SkipTransferSupplyMessage can be
used to skip certain Assembly Part Supply Messages when
transferring messages to Warehousing or Purchase Control.
Sessions where this Process Extension can be implemented:
- Transfer Assembly Part Supply Messages (tiasc8220m000)
- Generate and Transfer Assembly Part Supply Messages (Server)
(tiasc8215m000)
- Line Station - Assembly Part Supply Transfer (Batch)
(tiasc8510m000)
- Line Station - Assembly Part Supply Transfer (SILS)
(tiasc8520m000)
Fields that are available to be used in this Process Extension:
- All fields of table: Assembly Part Supply Transfer - Batch
(tiasc810)
- All fields of table: Assembly Part Supply Transfer - SILS
(tiasc820)
Extern Variables used in this process extension
extern  boolean   proc_ext_skip_transfer_supply_msg_is_batch
Note:   Tables must also be declared in the Process Extension. The
tables tiasc810 and tiasc820 are not current at the same time.
When called from the batch transfer, only tiasc810 is current;
when called from a SILS transfer, only tiasc820 is current.
Use the external variable
proc_ext_skip_transfer_supply_msg_is_batch to determine which
record is valid in the current call.
Pseudocode:
Below you can find an example for time range filtering.
Hook: Declarations
table tiasc810
table tiasc820
extern  boolean   proc_ext_skip_transfer_supply_msg_is_batch
Hook: ext.skip
function extern boolean ext.skip()
{
domain tiutcs planned.req.date.from
domain tiutcs planned.req.date.to
|* Set the desired time window
|* (customer-specific logic)
planned.req.date.from = <customer logic>
planned.req.date.to   = <customer logic>
|* Skip Batch messages outside time window
if proc_ext_skip_transfer_supply_msg_is_batch
then
|* Order Controlled/Batch - tiasc810 is current
if      tiasc810.prdt < planned.req.date.from
or  tiasc810.prdt > planned.req.date.to
then
return(true)
endif
else
|* Supply In Line Sequence - tiasc820 is current
if      tiasc820.prdt < planned.req.date.from
or  tiasc820.prdt > planned.req.date.to
then
return(true)
endif
endif
return(false)
}
```
