# OrderPlanning.SkipAlternateMaterialsHandling

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for OrderPlanning
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2176-2176

```baan
Skip Alternative Materials Replacement for Generate Order Planning.
This process extension is available from 2026.11 (KB3674077).
To implement this process extension, you can use the information below:
Usage:
Process Extension OrderPlanning.SkipAlternateMaterialsHandling can be
used to skip the process of replacing with alternative materials during
supply demand netting for Order Planning.
The Flow of ATP/CTP will be supported.
Sessions where this Process Extension can be implemented:
- Generate Order Planning (cprrp1210m000)
Extern Variables used in this process extension
- proc_ext_skip_altmathandling_company
- proc_ext_skip_altmathandling_scenario
- proc_ext_skip_altmathandling_item
Pseudocode:
Below you can find an example.
Hook: Declarations
extern domain   tcncmp          proc_ext_skip_altmathandling_company
extern domain   cpcom.plnc      proc_ext_skip_altmathandling_scenario
extern domain   cpitem          proc_ext_skip_altmathandling_item
Hook: ext.skip
function extern boolean ext.skip()
{
if proc_ext_skip_altmathandling_scenario = "200" and
proc_ext_skip_altmathandling_item = "CL1         ITEM_A"
then
return(true)
endif
return (false)
}
```
