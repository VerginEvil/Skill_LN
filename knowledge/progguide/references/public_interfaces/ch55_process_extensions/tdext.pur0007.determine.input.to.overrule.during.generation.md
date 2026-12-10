# tdext.pur0007.determine.input.to.overrule.during.generation

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for PurchaseOrderGenerate
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2273-2278

```baan
Syntax: long tdext.pur0007.determine.input.to.overrule.during.generation(
const           long             i.input.option.set,
ref             long             o.overruled.input.option.set )
Usage:        Expl:   Use this process-extension to customize the logic used during
purchase order line generation. Use it to overrule specific
input before the purchase order line is created.
Scope:
The extension is invoked for all generation origins (different
callers) and runs early in the generation process.
Be aware that amounts on the project-peg-level cannot be
overruled. If filled by the calling process, these remain as is.
How it works (high-level)
A request to generate a purchase order line can originate from
multiple sources. Regardless of origin, the same core generation
function is called with source-specific input.
Inside the core generation function, several preparatory steps
run before any purchase order or purchase order line is created:
* Input is normalized and validated.
* Default values for multiple fields are calculated from the
input and context.
* The process-extension (this hook) is invoked to allow
overrides of a small, pre-defined set of input.
* After the extension returns, defaulting and any subsequent
steps proceed using the final input values provided by the
extension.
When the extension is invoked
The extension is executed at an early stage of the generation
function. Because it runs early, values returned by the
extension will be used by later defaulting logic and can
therefore influence how other fields are derived.
Input that can be overruled
The list of input variables that can be overruled is given below.
Be aware, that if an option-set is returned with an unsupported
option, then LN will not overrule any input. Instead, standard
logic for generating the purchase order line will be applied.
Supported Processing Options for o.overruled.input.option.set:
NAME                                    TYPE
"tdpur400.ccon"                         domain  tcemno
"tdpur400.plnr"                         domain  tcemno
"tdpur400.ccur"                         domain  tcccur
"tdpur401.pric"                         domain  tcpric
"tdpur401.cupp"                         domain  tccuni
"tdpur401.prsg"                         domain  tcprsg
"tdpur401.porg"                         domain  tdgen.porg
"tdpur401.pmde"                         domain  tdpcg.made
"tdpur401.pmse"                         domain  tdpcg.prse
"tdpur401.disc1" .. "tdpur401.disc11"   domain  tcdisc
"tdpur401.ldam1" .. "tdpur401.ldam11"   domain  tddiam
"tdpur401.dorg1" .. "tdpur401.dorg11"   domain  tdgen.dorg
"tdpur401.dmty1" .. "tdpur401.dmty11"   domain  tdpcg.maty
"tdpur401.dmde1" .. "tdpur401.dmde11"   domain  tdpcg.made
"tdpur401.dmse1" .. "tdpur401.dmse11"   domain  tdpcg.prse
"tdpur401.dmth1" .. "tdpur401.dmth11"   domain  tddmth
"tdpur401.cdis1" .. "tdpur401.cdis11"   domain  tccdsc
"tdpur401.dtrm"                         domain  tcyesno
"tdpur401.elgb"                         domain  tcyesno
"tdpur401.oamt"                         domain  tcamnt
"tdpur401.cuva"                         domain  tcpric
Pseudocode:
Below an example is given:
|* Read the context
ret = ProcessingOptionSet.Read(
i.input.option.set,
my.exception.message1,
my.exception.id1,
|* option name                  option-variable                 option
default
"PurchaseOrderOrigin",          purchase.order.origin,          empty,
"SourceGeneratingProcess",      source.generating.process,      0,
"BuyFromBusinessPartner",       buy.from.bp,                    "",
"ShipFromBusinessPartner",      ship.from.bp,                   "",
"PurchaseOffice",               purchase.office,                "",
"Item",                         item,                           "",
"Buyer",                        buyer,                          "",
"Planner",                      planner,                        "")
if <some.condition> then
|* No overruling
return(0)
endif
|* Fill o.overruled.input.option.set to overrule the
|* given input below.
return(ProcessingOptionSet.Create(
o.overruled.input.option.set,           |* ref
my.exception.message1,                  |* ref
my.exception.id1,                       |* ref
"tdpur400.ccon",        "Johnson",
"tdpur400.plnr",        "Smith"))
Pre:    N.A.
Post:   N.A.
Input:  i.input.option.set      - An Option-Set that contains several
attributes regarding the purchase
order/purchase order line that is
about to be created.
The contents of a Processing Option
Set can be read via a call to
ProcessingOptionSet.Read()
in DLL tcextextapi. After the call the
option set can be deleted by calling
ProcessingOptionSet.Delete()
Supported Processing Options and their type:
NAME                                            TYPE
"PurchaseOrderOrigin"                           domain  tdpur.corg
"SourceGeneratingProcess"                               long
"OriginatingOrder"                              domain  tcorno
"OriginatingLine"                               domain  tcpono
"OriginatingSequence"                           domain  tcpono
"BuyFromBusinessPartner"                        domain  tccom.bpid
"ShipFromBusinessPartner"                       domain  tccom.bpid
"PurchaseOffice"                                domain  tccwoc
"Item"                                          domain  tcitem
"Buyer"                                         domain  tcemno
"Planner"                                       domain  tcemno
"Currency"                                      domain  tcccur
"Price"                                         domain  tcpric
"PriceUnit"                                     domain  tccuni
"PriceStage"                                    domain  tcprsg
"PriceOrigin"                                   domain  tdgen.porg
"PriceMatrixDefinition"                         domain  tdpcg.made
"PriceMatrixSequence"                           domain  tdpcg.prse
"DiscountPercentage1"
.. "DiscountPercentage11"               domain  tcdisc
"DiscountAmount1"
.. "DiscountAmount11"                   domain  tddiam
"DiscountOrigin1"
.. "DiscountOrigin11"                   domain  tdgen.dorg
"DiscountMatrixType1"
.. "DiscountMatrixType11"               domain  tdpcg.maty
"DiscountMatrixDefinition1"
.. "DiscountMatrixDefinition11"         domain  tdpcg.made
"DiscountMatrixSequence1"
.. "DiscountMatrixSequence11"           domain  tdpcg.prse
"DiscountMethod1"
.. "DiscountMethod11"                   domain  tddmth
"DiscountCode1"
.. "DiscountCode11"                     domain  tccdsc
"Determining"                                   domain  tcyesno
"Eligible"                                      domain  tcyesno
"OrderLineAmount"                               domain  tcamnt
"CustomsValue"                                  domain  tcpric
Explanation for some of the supported Processing Options:
PurchaseOrderOrigin
- The Purchase Order Origin from / for
which the purchase order is generated.
SourceGeneratingProcess
- Indicates the source process from /
for which the purchase order is
generated and where an order header
can be created.
Possible Values:
0           Undefined - Use
PurchaseOrderOrigin
to determine the source
process
1           Sales Order Components
(Kitting)
2           Return Rejected
OriginatingOrder
The originating order. This field is
guaranteed to be filled in case of the
following values for i.origin:
* tdpur.corg.sls (Sales)
* tdpur.corg.inquiries (RFQ's)
* tdpur.corg.requisition (Requisition)
* tdpur.corg.subc.pur.order
(Subcontracting Purchase Order)
* tdpur.corg.price.calc (Price Calculation)
For other origins, the originating order
may be filled or not, depending on the
scenario.
OriginatingLine
Originating line. May be filled or not.
See 'OriginatingOrder'.
OriginatingSequence
Originating sequence. May be filled or not.
See 'OriginatingOrder'.
Price and Discount fields
If the price and discount fields are not
explicitly set during the generation
process, either by LN or by this process
extension, the prices and discounts are
determined according to LN's standard
pricing logic.
Please note that this standard pricing
logic also has a process extension to
override prices and
discounts. It provides additional
context that may be used to determine
alternative prices or discount values.
Discount fields
Discount fields are multi-level. If you
overrule a single element and want the
remaining elements to retain their
current values, you must still provide
all elements. Supplying only one element
will result in only that element being
returned.
OrderLineAmount
If both the quantity and price are
non-zero, set OrderLineAmount to 0.0
to let the DAL recalculate the order
amount.
Be aware that amounts on the
project-peg-level cannot be overruled.
If filled by the calling process,
these remain as is.
PurchaseUnit
Purchase Unit, can be empty
The following generation sources can be affected by the process
extension. These processes are either identified by the origin
(PurchaseOrderOrigin) or by the value of
i.source.generating.process.
Source Process                  Value of PurchaseOrderOrigin
- Unexpected Warehouse Receipts         tdpur.corg.wh.receipt
- RFQ                                   tdpur.corg.inquiries
- Subcontracting Purchase Order         tdpur.corg.subc.pur.order
- Subcontracting Purchase Schedule      tdpur.corg.subc.pur.sched
- Production                            tdpur.corg.sfc
- Planning                              tdpur.corg.mrp
- Purchase Payment (Pay on Use)         tdpur.corg.payment
- Price Calculation                     tdpur.corg.price.calc
- Sales                                 tdpur.corg.sls
- Warehousing                           tdpur.corg.inv
- Contract Delivery Scheme              tdpur.corg.contracts
- Service Material Cost Lines           tdpur.corg.sma
- Maintenance Work Order                tdpur.corg.wcs
- Price Calculator                      tdpur.corg.price.calc
- Assembly                              tdpur.corg.asc
- List items                            tdpur.corg.manual
- Net Prices per Buy-from Business      tdpur.corg.manual
Partner
- Copy BOM                              tdpur.corg.manual
- Project (PRP Orders)                  tdpur.corg.project
- Requisition                           tdpur.corg.requisition
- Orders generated through external     tdpur.corg.manual
integrations: BOD/BDE/...
Source Process                  Value of SourceGeneratingProcess
- Sales Order Components (Kitting)      1
- Return Rejected                       2
BuyFromBusinessPartner          - Buy-from Business Partner
ShipFromBusinessPartner         - Ship-from Business Partner
PurchaseOffice                  - Purchase Office
Item                            - Item
Buyer                           - Buyer
Planner                         - Planner
Currency                        - Currency
Price                           - Price
PriceUnit                       - Purchase Price Unit
PriceStage                      - Price Stage
PriceOrigin                     - Price Origin
PriceMatrixDefinition           - Price Matrix
PriceMatrixSequence             - Price Matrix Sequence
DiscountPercentage1..11         - Line Discount
DiscountAmount1..11             - Discount Amount
DiscountOrigin1..11             - Discount Origin
DiscountMatrixType1..11         - Discount Matrix Type
DiscountMatrixDefinition1..11   - Discount Matrix
DiscountMatrixSequence1..11     - Discount Matrix Sequence
DiscountMethod1..11             - Discount Method
DiscountCode1..11               - Discount Code
Determining                     - Determining
Eligible                        - Eligible
OrderLineAmount                 - Order Line Amount
CustomsValue                    - Customs Value
output:
o.overruled.input.option.set
- Processing Option Set. If 0, then no
overruling of input will be done.
Standard LN logic will be executed.
A Processing Option Set can be created
via a call to ProcessingOptionSet.Create()
in DLL tcextextapi. After the call the
option set can be deleted by calling
ProcessingOptionSet.Delete()
The Processing Option Set must be
created as a list of key-value pairs.
Supported options are listed above.
If an option-set is returned with an
unsupported option, then LN will not
overrule any input. Instead, standard
logic for generating the purchase order
line will be applied.
Return: 0                       - Success
<> 0                    - When an error occurs.
The standard logic for generating the
purchase order line will be applied.
```
