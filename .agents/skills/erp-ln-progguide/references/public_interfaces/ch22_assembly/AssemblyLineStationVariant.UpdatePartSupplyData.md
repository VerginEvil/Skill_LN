# AssemblyLineStationVariant.UpdatePartSupplyData

> Chapter: Chapter 22 Public Interfaces for Assembly
>
> Group: Public Interfaces for AssemblyLineStationVariant
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 895-897

```baan
DLL:   tiextascapi
This function is available from 2026.11 (KB3650653).
Syntax: long AssemblyLineStationVariant.UpdatePartSupplyData(
domain  tcorno           iAssemblyOrder,
domain  tccwoc           iLineStation,
long             iProcessingOptionSet,
ref             boolean          oSomeOrdersProcessed,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   Use this Public Interface to update Assembly Part Supply Data
for Line Station Variants.This Public Interface mirrors the
behavior of session Update Line Station Variant - Assembly Part
Supply Data (tiasc2222m000).
Pre:    There should be no pending logical transaction before calling
this function.
Post:   No need to commit or abort the process; that is handled within
the function.
Input:  iAssemblyOrder          Assembly Order.
iLineStation            Line Station.
iProcessingOptionSet    Processing Option Set (Optional).
If 0, then user default/session
default values are applied.
A Processing Option Set can be created
via a call to ProcessingOptionSet.Create()
in DLL tcextextapi. After the call the
option set can be deleted by calling
ProcessingOptionSet.Delete().
Processing Options have a direct relationship with the form fields
on session Update Line Station Variant - Assembly Part Supply Data
(tiasc2222m000) and are not explained in further detail here. Please
refer to the session help for additional information.
Update Line Station Variant - Assembly Part Supply Data options which
are not available as Processing Options will get defaulted in accordance
with the session logic.
NAME                            TYPE            DEFAULT
AssemblyOrderFrom       domain  tcorno          explained below
AssemblyOrderTo         domain  tcorno          explained below
LineStationFrom         domain  tccwoc          explained below
LineStationTo           domain  tccwoc          explained below
ShopFloorWarehouseFrom  domain  tccwar          explained below
ShopFloorWarehouseTo    domain  tccwar          explained below
AssemblyKitFrom         domain  tcakit          explained below
AssemblyKitTo           domain  tcakit          explained below
AssemblyPartFrom        domain  tcitem          explained below
AssemblyPartTo          domain  tcitem          explained below
ChangeSupplyData        domain  tcyesno         tcyesno.no
UpdateFixedSupplyData   domain  tcyesno         tcyesno.no
NewSupplyType           domain  tcsupt          empty
NewSupplyCode           domain  tiasc.supc      ""
NewShipFromBusinessPartner
domain  tiasc.supc      ""
NewAssemblyKit          domain  tcakit          ""
NewSupplyType, NewSupplyCode, NewShipFromBusinessPartner, NewAssemblyKit
are only relevant when ChangeSupplyData is YES.
Default values:
*From -                 If the input variable field i* is given, it
will be used as the default value, otherwise it
will be defaulted with blank.
*To -                   If the "*From" field is provided then "*To"
field will be defaulted with "*From" field,
otherwise the "*To" fields will be defaulted to
their maximum domain value.
For example:
AssemblyOrderFrom -     If the input variable field iAssemblyOrder is
given, it will be used as the default value,
otherwise it will be defaulted with blank.
AssemblyOrderTo -       If AssemblyOrderFrom field is set, then
AssemblyOrderTo field will be the defaulted
with AssemblyOrderFrom field, otherwise the
AssemblyOrderTo field will be defaulted to
the maximum domain value (i.e. "ZZZZZZZZZ").
Output: oSomeOrdersProcessed    True: If one or more Order(s) Processed.
False: Nothing is processed.
oExceptionMessage       The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       OK, when multiple orders were selected,
the output variable oSomeOrdersProcessed
can be used to determine whether or not
orders were processed.
When a single order was given via
iAssemblyOrder, the order was processed
successfully.
<> 0                    Otherwise.
When a single order was given via
iAssemblyOrder, the order could not be
processed.
```
