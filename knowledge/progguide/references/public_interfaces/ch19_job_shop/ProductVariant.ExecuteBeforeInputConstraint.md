# ProductVariant.ExecuteBeforeInputConstraint

> Chapter: Chapter 19 Public Interfaces for Job Shop
>
> Group: Public Interfaces for ProductVariant
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 688-688

```baan
DLL:   tiextpcfapi
This function is available from 2026.12 (KB3709190).
Syntax: long ProductVariant.ExecuteBeforeInputConstraint(
domain  tccpva           iProductVariant,
domain  tcolid           iOptionListID,
domain  tcitem           iItem,
domain  tccnsc           iConstraintCode,
domain  tccpft           iProductFeature,
domain  tccopt           iOption,
ref     domain  tccopt           oOption,
ref             boolean          oInputAllowed,
ref             boolean          oDisplay,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface executes the Before Input constraint of a
Product Variant for a single Product Feature. It evaluates the
constraint rules that run prior to input and returns the preset
(default) option value for the feature together with the field
permissions (whether the field is input-enabled and whether it
is displayed). This is a read-only function that performs a
calculation.
Pre:    N.A.
Post:   N.A.
Input:  iProductVariant         - Product Variant. (Mandatory).
iOptionListID           - OptionList ID.
iItem                   - Item.
iConstraintCode         - Constraint Code. (Mandatory).
iProductFeature         - Product Feature. (Mandatory).
iOption                 - Current Option Value. For a product
feature of type double, the value must
be supplied in point (decimal)
notation.
Output: oOption                 - Computed preset/default option value.
oInputAllowed           - Input option.
oDisplay                - Display option.
oExceptionMessage       - The last message, if any message is
found. If more than one message is
given these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - Constraint is executed.
<> 0                    - Error Occurred.
```
