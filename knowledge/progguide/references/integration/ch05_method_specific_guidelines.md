# Method-Specific Guidelines

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

This chapter discusses guidelines to take into account when implementing standard methods.

## General

### Method Dependencies

The dependencies in the following table must be taken into account.
Notes
You must also implement
If you implement
UnsubscribeEvent
SubscribeEvent
PublishEvent
SubscribeEvent
Unless the SubscribeEvent has an on execute hook
and no default behavior.
Show
SubscribeEvent
You don’t have to implement the SubscribeList; it
is available automatically based on the List method
List
SubscribeList
PublishEvent
SubscribeList
Unless the BID has no subcomponents
Create, Delete
Change
Unless the BID has no subcomponents
Show, Change
Delete
For BODs, the (protected) PublishEvent method must be available, but no SubscribeEvent and
UnsubscribeEvent methods are needed.

### Method Arguments

The following table specifies the requirements for the method argument scope per method.
Method argument implementations
Method
Scope ‘out’, except for unrelated attribute implementations that repre-
sent the identifiers of parent components, which must have scope ‘in-
out’.
List
Scope ‘out’, except for identifying attribute implementations, which
must have scope ‘inout’
Show
Scope ‘in’ or ‘inout’, except for attributes for which the value is generated
in LN, which must have scope ‘out’
Create
Scope ‘in’ or ‘inout’, except for identifying attributes, which must have
scope ‘in’.
Change
Scope ‘in’; only method argument implementations exist for identifying
attributes.
Delete
No arguments
SubscribeEvent
No arguments
UnsubscribeEvent
Scope ‘in’
PublishEvent
Scope ‘in’
OnEvent
No arguments
SubscribeList
No implementation needed
SupportsProcessingScope
No arguments
SupportsReferentialIntegrity
Scope ‘in’; only method argument implementations exist for identifying
attributes.
CreateRef
Scope ‘in’; only method argument implementations exist for identifying
attributes.
DeleteRef

### Processing Order

The processing order for standard methods must be as follows:

### Processing Order

Method
topDown or batch (batch only if the method has an on execute hook and
no default behavior) (*)
List
topDown or batch (batch only if the method has an on execute hook and
no default behavior) (*)
Show
topDown or batch (batch only if the method has an on execute hook and
no default behavior)
Create
topDown or batch (batch only if the method has an on execute hook and
no default behavior)
Change

### Processing Order

Method
bottomUp or batch (batch only if the method has an on execute hook
and no default behavior)
Delete
batch
SubscribeEvent
batch
UnsubscribeEvent
batch
PublishEvent
batch
OnEvent
batch
SubscribeList
No implementation needed
SupportsProcessingScope
batch
SupportsReferentialIntegrity
topDown or batch (batch only if the method has an on execute hook and
no default behavior)
CreateRef
bottomUp or batch (batch only if the method has an on execute hook
and no default behavior)
DeleteRef

## List and Show Methods

### Overview

The List and Show methods can be customized.
The most important differences with older versions are:
•
Method hooks (before execute, on execute, after execute) can now be used for the List and Show methods.
•
The new implementation allows for more complex mappings. In the BII you can use non-root tables that
are not linked to the root table through the identifiers of both tables.
•
The filtering is enhanced. You can use complex filters across components, such as Order.status = 'Open'
and (Line.item = 'ABC' or Line.Item = 'DEF') or Order.deliveryDate is empty.
Note:  The changes do not necessarily result in a better performance for List and Show. In a number of cases,
the increased flexibility will even result in longer response times.
Complex mappings
For the List and Show methods, the relation between root and non-root tables need not be defined through
the table identifiers. Relations between components must always be at the 'inside'.

### Implementing Hooks for List and Show

Introduction
Hooks can be used for the List and Show methods. To a large extent, the flow for List and Show is comparable
to the flow for other top-down methods such as Create or Change. However, some differences exist, because
the number of component instances processed for Create and Change depend on the request contents, while
the number of component instances processed for List and Show depend on the data that is read from the
database.
Consequently, in the before execute hook for Create and Change you are sure a specific instance is being
processed. In case of List and Show the next instance has not been read yet, and may not even exist. So for
List and Show the before, on and after method hooks are invoked per instance, but these functions are
executed 'once too often'. This is because the last invocation of the execute function will fetch nothing. In
the before execute and on execute hooks for Create and Change, all attribute values will be input, while in
case of List and Show most attribute values will be output only.
Note:  A List or Show method cannot be bottom-up. They can only be top-down or batch. If List and/or Show
are implemented as batch methods, the interfaces differ.
The implementation for Show is comparable to the implementation of List. The main difference is that the
input differs for the top-level component. Actually, we can say that the Show is a special type of List, having
a filter on the identifiers for the top-level component. Although technically the Show method is not
implemented this way.
In case of a batch implementation for the List method, the on execute hook must handle the filter, selection,
iterator and 'maxNumberOfObjects'. In case of a top-down implementation, the iterator and
'maxNumberOfObjects' are handled in the public layer. You do not need to take these into account in the
hook code.
Regarding selection and filtering see the following section.
Selected Attributes
Which attributes are selected is not communicated through input parameters for the hooks. Instead, the
following helper function is available:
boolean attributeIsSelected(i.componentName, i.attributeImplementationName)
This helper function can be used in the before, on and after execute hook. It cannot be used if the List/Show
is implemented as a batch method.
Input is the attribute implementation name as defined in the BII. and the component name as defined in the
BII. Note that for top-down or bottom-up implementations the component name is superfluous. But for batch
implementations it isn't. For that reason the component name must be specified.
Example:
if attributeIsSelected(Order, businessPartnerName) then
...
Note:  Both the component name and the attribute implementation are not (quoted) strings, do not invoke
this function using attributeIsSelected("Order", "orderNumber"), but use attributeIsSelected(Order,
orderNumber) instead.
Also note that the attribute implementation name may differ from the public attribute name, especially if
attribute grouping is used. For example, you can use: attributeIsSelected(Order, Header_IDs_orderNumber).
The return value is true if the attribute implementation is selected, and false if not. In case of derived protected
attributes (having an on set hook), selection is also derived from the selection of the public attribute. For
example, for an internalOrderNumber which is derived from the public orderNumber, attributeIsSelected(Order,
internalOrderNumber) will return true if attributeIsSelected(Order, orderNumber) returns true
Filtering
The filter used in the List or Show request is available as input (i.filter) for the before execute hook and the
on execute hook. The filter is an xml structure containing a standard filter as used for the List and Show
methods. If no filtering is applied, the filter may be 0 or contain an empty filter node (<Filter/>).
In case of a batch implementation, the hook must take care that filtering is done. If the List or Show request
is delegated to another business object, that business object will take care of that.
In case of a top-down implementation, the filter does not have to be used in the on execute hook. The standard
generated logic will apply ‘postfiltering’ if needed. Postfiltering is needed in two situations. (1) If one of the
components being filtered has an on execute hook. (2) If one of the components being filtered does not have
an on execute hook itself, but has a parent that has an on execute hook. That means the filter is applied after
building the response message. However, the filter can be used in the on execute hook to optimize performance,
by reducing the number of component instances being returned.
Example
For top-level and child components the input and output method arguments for the method hooks are
described here using examples.
In these examples we assume that the following structure exists:
•
Component Order
•
Attribute orderNumber
•
Group Customer
•
Attribute name
•
Component Line
•
Attribute lineNumber
•
Attribute item
Let's furthermore assume that the orderNumber is a calculated attribute and internally two attribute
implementations exist: orno1 and orno2
The following attribute implementations are listed as method argument implementations:
Show
List
Component
Input/output: orderNumber
Output: Customer_name
Input: none
Output: orderNumber, Customer_name
Order
Input: orno1, orno2 (*)
Output: lineNumber, item
Input: orno1, orno2 (*) Output: lineNumber,
item
Line
(*) Do not use orderNumber here!
If two orders exist, where the first one has two lines and the second one has no lines, the hooks will be invoked
as follows:
Notes
Component - Hook
Order - Before execute
Fetches first order
Order - On execute
Line - Before execute
Fetches first line
Line - On execute
Line - After execute
Line - Before execute
Fetches second line
Line - On execute
Line - After execute
Line - Before execute
Fetches nothing
Line - On execute
Line - After execute
Order - After execute
Order - Before execute
Fetches second order
Order - On execute
Line - Before execute
Fetches nothing
Line - On execute
Line - After execute
Order - After execute
Order - Before execute
Fetches nothing
Order - On execute
Notes
Component - Hook
Order - After execute
The 'after execute' hook is invoked even though nothing is fetched, to enable cleaning up any data or state
that was initialized in the 'before execute' or 'on execute' hook.
Details on the before, on and after execute hook are described in the following section.
Note:  A subset of the hooks can be implemented. Implementing an on execute hook for one component
doesn't mean it has to be done for the other components as well. And implementing an on execute hook
doesn't always mean you also must implement a before execute hook.
Before Execute Hook
This hook is executed before each fetch (even if nothing will be fetched!).
Show
List
Before Execute
i.filter,
Public identifiers:
i.orderNumber, i.orderNumber.is-
Set
i.filter
Input for top-level component
Internal identifiers from parent component:
i.orno1, i.orno2, orno1.isSet, i.orno2.isSet
Input for child component
o.cancel
Output
Note:  for the List/Show methods the 'isSet' input parameters are not really needed, because the input
identifiers will always be set.
In case of a subcomponent, whether lines for a new order must be retrieved can be detected through the
input arguments for the order number. So no specific input parameter exists to indicate this.
On Execute Hook
This hook is executed on each fetch.
Show
List
On Execute
i.filter,
Public identifiers:
i.orderNumber, i.orderNumber.is-
Set
i.filter
Input for top-level component
Show
List
On Execute
Internal identifiers from parent component:
i.orno1, i.orno2, orno1.isSet, i.orno2.isSet
Input for child component
o.anythingFetched,
All attribute arguments:
o.orderNumber, o.orno1, o.orno2, o.Customer_name, o.orderNum-
ber.isSet, o.orno1.isSet, o.orno2.isSet, o.Customer_name.isSet
Output for top-level component
o.anythingFetched,
All attribute arguments:
o.orno1, o.orno2, o.lineNumber, o.item, o.orno1.isSet, o.orno2.isSet,
o.lineNumber.isSet, o.item.isSet,
Output for child component
The on execute hook must set o.anythingFetched to the correct value. If it is set to true then the data will be
retrieved and an object or component instance is added to the List/Show response. If it is set to false then in
case of a subcomponent the process will continue reading the next parent, and in case of the top-level
component, the execution for the method will be finalized
Note:  For List/Show we do not support io.default. If an on execute hook is defined, the default behaviour
cannot be used. The reason is that the default behaviour requires initialization (building a query, parsing and
executing it) that cannot be done anymore at the moment of 'on execute'. Additionally, we cannot switch
between default behaviour or not per instance, because of the state that is used while reading the database.
After Execute Hook
This hook is executed after each fetch and also after the last execute, when nothing is fetched.
Show
List
After Execute
i.anythingFetched, i.errorOccurred,
All attribute arguments:
i.orderNumber, i.orno1, i.orno2, i.Customer_name, i.orderNumber.is-
Set, i.orno1.isSet, i.orno2.isSet, i.Customer_name.isSet
Input for top-level component
i.anythingFetched, i.errorOccurred,
All attribute arguments:
i.orno1, i.orno2, i.lineNumber, i.item, i.orno1.isSet, i.orno2.isSet,
i.lineNumber.isSet, i.item.isSet
Input for child component
None
Output
The i.anythingFetched will indicate whether the last (on) execute returned any data. Compare the
o.anythingFetched parameter of the on execute hook. The i.errorOccurred will indicate whether the last (on)
execute resulted in an error. If so, i.anythingFetched will be false. The after execute hook is invoked in case
of error to enable any cleaning up of state that was set in the before or on execute hook.
Impact on Other Methods
The reference methods will need to be changed if a component is not mapped to a table (so the List/Show
methods will have an on execute hook defined). In that case the reference methods will also need an on
execute hook.

### Traversal by Association

When developing business interfaces, associations from one business object to another can be defined.
Associations are modeled in the BID using the LN Studio. An association contains an association name and
the name of the associated business object, as well as a relation from attributes of the business object to all
identifiers of the associated business object or component. Such a relation is one-to-one or many-to-one.
Multiple associations can exist from one business object or one component to another. For example, an Order
business object or an OrderLine component may contain multiple currency codes or unit codes.
Associations can be used to explicitly add an associated attribute to a BID. For example, adding an
itemDescription attribute in an order line. This functionality was available already in the Integration 6.1 release
on top of Enterprise Server 8.3.
For traversal by association, the developer does not have to add the associated attributes to the BID or BII.
Instead, they can be selected at runtime.
For example, if an itemCode is available on an OrderLine component and an association called ‘OrderedItem’
to the Item business object is defined, then a client application can include the following in a List or Show
selection:
<Selection>
<selectionAttribute>OrderLine.OrderedItem.Item.itemDescription</selectionAttribute>
<selectionAttribute>OrderLine.OrderedItem.Item.itemGroup</selectionAttribute>
<selectionAttribute>OrderLine.OrderedItem.Item.cataloguePrice</selectionAttribute>
</Selection>
Note:  To make use of traversal by association, both the invoked business object and the associated business
object must be generated from LN Studio. Additionally, the generators for BDE proxies (such as Java and
.Net) may not support the user of traversal by association at runtime.
In LN Studio you can model association relationships in the BII without a corresponding association in the
BID. In that case traversal by association cannot be used. You can however use the association in an attribute
implementation.
Traversal by association is available with List, Show, SubscribeList and SubscribeEvent methods. In case of
SubscribeEvent, events occurring on the associated business object are by default not detected and published
for the subscribed business object.
Note:  Traversal by association can only be used for selections; it cannot be used in filters.
Additionally, the business object runtime only supports associations if:
•
An association does not have the same name as an attribute, attribute group or subcomponent.
•
The association is defined from a single component, using attributes from that component only. In the
LN Studio, you cannot model an association from multiple components. For example, if a
PurchaseOrderLine contains a ‘relatedSalesOrderLine’ attribute and the PurchaseOrder (not the
PurchaseOrderLine component) contains a ‘relatedSalesOrder’ attribute, you cannot use these to associate
to the SalesOrderLine.
•
The associated business object (or component) is referred to through all its public identifiers. For example,
through the itemCode for an association to an Item business object, or through the salesOrderNumber
and lineNumber for an association to the SalesOrderLine component of a SalesOrder business object.
This is enforced by the LN Studio user interface.

## Referential Integrity Methods

When using the Business Object Repository, referential integrity tables were automatically generated when
converting to runtime. This is not the case anymore from the LN Studio. This section describes how to set up
referential integrity methods.
Note:  According to the DeleteRef specifications in the BDE standard, all references for a specific referenceID
can be deleted by using no or an empty data area. This functionality is currently unsupported in LN. Instead,
delete all references by explicitly specifying the business object instances (or component instances) for which
a reference was defined. In other words, the data area used for the CreateRef must also be used for the
corresponding DeleteRef.
Let’s for example assume a BII exists for LN. Two components are defined, called ‘Order’ and ‘OrderLine’.
The mapping to tables and columns is as follows:
Column
Table
Attribute / Attribute Implementation
Component
orno
ppmmm001
orderNumber
Order
orno
ppmmm002
orderNumber (not a public attribute)
OrderLine
lino
ppmmm002
lineNumber
OrderLine
In the following section we will show how to implement the CreateRef and DeleteRef methods for both the
Order and the OrderLine.

### Table Definitions and DALs

In LN, create the following two tables:
•
ppmmm901
•
ppmmm902
The tables must be created in a VRC that is equal to, or is a predecessor of, the VRC that will contain the
generated libraries for the LN business object implementation.
The tables must have the following definition:
Table ppmmm901 – External References for ppmmm001.
Notes
Domain
Column
mandatory
Same as ppmmm001.orno
orno
mandatory
A string(40) domain such as tcmcs.st40
ref_rkey
combined (orno, ref_rkey), primary key
n/a
cmba
combined (orno), reference to ppmmm001.orno,
mandatory reference using lookup check
n/a
cmbb
Note:
Strictly spoken the combined columns are not needed in this case, but they are used to keep the definition
consistent for all referential integrity tables.
A mandatory reference to the component’s root table must always be defined; otherwise the CreateRef will
not have any effect, because the referential integrity can not be checked.
Table ppmmm902 – External References for ppmmm002:
Notes
Domain
Column
mandatory, part of primary key
Same as ppmmm002.orno
orno
mandatory, part of primary key
Same as ppmmm002.orno
lino
mandatory, part of primary key
A string(40) domain such as tcmcs.st40
ref_rkey
combined (orno, lino, ref_rkey), primary key
n/a
cmba
combined (orno, lino), reference to ppmmm002.cmba
(orno, lino), mandatory reference using lookup check
n/a
cmbb
Convert the table definitions to runtime. Create the tables in the companies as needed and create a DAL (Data
Access Layer) script for each table.
Note:  The column names for ref_rkey and the identifiers must be as specified earlier in the tables. In other
words, the Reference Key column must always be called ‘ref_rkey’, and the identifier columns must always
have the same code as columns for the component’s root table.
This implies that we cannot define reference tables for BIIs having no mapping to (other) tables. In theory we
can, but the referential integrity will not be checked if there is no reference in the data model from the reference
table to the business object component’s root table.

### BII

In the LN Studio, import the tables. Link them to the corresponding components and set the ‘Is Referential
Integrity Table’ property to ‘true’. The ‘Is Root Table’ property must be ‘false’. There is no need to explicitly
define a relation between the component’s root table and its referential integrity table. Additionally, no
attribute implementations must be mapped to referential integrity table columns.
