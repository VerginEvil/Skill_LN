# Pricing.StartLineDiscounts

> Chapter: Chapter 13 Public Interfaces for Pricing
>
> Group: Public Interfaces for Pricing
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 527-530

```baan
DLL:   tdextpcgapi
This function is available from 2026.12 (KB3693489).
Syntax: long Pricing.StartLineDiscounts(
long             iStartMode,
long             iProcessingOptionSet,
const   domain  tdgen.dorg       iDiscountOrigin(),
const   domain  tcdisc           iDiscountPercentage(),
const   domain  tddiam           iDiscountAmount(),
const   domain  tccdsc           iDiscountCode() fixed,
const   domain  tddmth           iDiscountMethod(),
const   domain  tdpcg.maty       iDiscountMatrixType(),
const   domain  tdpcg.made       iDiscountMatrixDefinition() fixed,
const   domain  tdpcg.prse       iDiscountMatrixSequence(),
ref             boolean          oChangesMade,
ref     domain  tdgen.dorg       oDiscountOrigin(),
ref     domain  tcdisc           oDiscountPercentage(),
ref     domain  tddiam           oDiscountAmount(),
ref     domain  tccdsc           oDiscountCode() fixed,
ref     domain  tddmth           oDiscountMethod(),
ref     domain  tdpcg.maty       oDiscountMatrixType(),
ref     domain  tdpcg.made       oDiscountMatrixDefinition() fixed,
ref     domain  tdpcg.prse       oDiscountMatrixSequence(),
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This Public Interface starts the Line Discounts session
(tdpcg0200m200) for a single order line, showing its
multiple line discounts and allowing the user to review and
change them. On return, the possibly changed discount fields
are passed back to the caller, together with an indication of
whether anything was changed.
This interface supports sales, purchase and service orders,
as well as quotations and contracts. The applicable order type
is selected through the processing option TypeOfOrder, together
with the matching line fields.
The caller passes the current discount fields and the line's
pricing context (through the processing option set). After the
user closes the session, the caller reads back the discount
fields and, when oChangesMade is true, applies them to its own
record (for example with update.occ()).
Pre:    Call ProcessingOptionSet.Create() to obtain
iProcessingOptionSet.
Post:   Delete the option set by calling
ProcessingOptionSet.Delete().
Input:  iStartMode - Not Used
The session always starts in MODAL mode, which means
that the parent session is blocked until the child
session exits.
iProcessingOptionSet
Processing Option Set: a processing option set
number referring to the processing option set
created through a call to ProcessingOptionSet.Create()
in DLL tcextextapi.
Supported Processing Options and their defaults are listed
below. Options that are not supplied are defaulted. Mandatory
options are marked with an asterisk (*). Most options correspond
to a table-field of the calling entity (for example a sales
order line or purchase order line). Supply the value from that
field to obtain correct results.
NAME                    TYPE                    DEFAULT
================================================================
(*)  TypeOfOrder             domain  tdpcg.tyor      empty
Currency                domain  tcccur          ""
Item                    domain  tcitem          ""
ManufacturerPartNumber  domain  tcmpnr          ""
Manufacturer            domain  tcmcs.cmnf      ""
Quantity                domain  tcqsl1          0
QuantityUnit            domain  tccuni          ""
QuantityUnitConvFactor  domain  tcconv          0.0
Price                   domain  tcpric          0.0
PriceUnit               domain  tccuni          ""
PriceUnitConvFactor     domain  tcconv          0.0
Office                  domain  tccwoc          ""
ReadOnly                boolean                 false
CalculateAmounts        boolean                 false
Explanation of selected Processing Options:
TypeOfOrder
- The Type of Order. Allowed values:
tdpcg.tyor.gs           General Sales
tdpcg.tyor.so           Sales Order
tdpcg.tyor.sq           Sales Quotation
tdpcg.tyor.sc           Sales Contract
tdpcg.tyor.gp           General Purchase
tdpcg.tyor.po           Purchase Order
tdpcg.tyor.pq           Request for Quotation
tdpcg.tyor.pc           Purchase Contract
tdpcg.tyor.sr           General Service
tdpcg.tyor.sr.msc       Maintenance Sales Order
tdpcg.tyor.sr.quote     Service Quote
tdpcg.tyor.sr.soc       Service Order
ReadOnly
- Indicates whether the session starts in
read-only mode, preventing changes to the
discounts.
CalculateAmounts
- Indicates whether the session recalculates
the amounts whenever a discount is changed.
The recalculation is local to the session
and shows the effect of the changed
discounts on the amounts.
|***************************************************************
|* Discount fields (Input)
|***************************************************************
iDiscountOrigin                 - Discount Origin
iDiscountPercentage             - Discount Percentage
iDiscountAmount                 - Discount Amount
iDiscountCode                   - Discount Code
iDiscountMethod                 - Discount Method
iDiscountMatrixType             - Discount Matrix Type
iDiscountMatrixDefinition       - Discount Matrix Definition
iDiscountMatrixSequence         - Discount Matrix Sequence
Output: oChangesMade                    - True if one of the discount
related fields has been changed
in tdpcg0200m200
oDiscountOrigin                 - Discount Origin
oDiscountPercentage             - Discount Percentage
oDiscountAmount                 - Discount Amount
oDiscountCode                   - Discount Code
oDiscountMethod                 - Discount Method
oDiscountMatrixType             - Discount Matrix Type
oDiscountMatrixDefinition       - Discount Matrix Definition
oDiscountMatrixSequence         - Discount Matrix Sequence
oExceptionMessage               - The last message if any
message is found. If more than
one message is given, these
are present in the
oExceptionID.
oExceptionID                    - An ID that refers to the
exception information. Use
the functions in Exception to
get all relevant information.
Return: 0                               - Session started
<> 0                            - Error.
```
