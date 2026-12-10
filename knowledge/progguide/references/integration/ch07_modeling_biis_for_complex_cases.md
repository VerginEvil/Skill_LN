# Modeling BIIs for Complex Cases

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

When creating a BII, the components, attributes and methods from a BID must be translated to the data and
logic in LN and vice versa. This may be a complex job, especially when the BID structure differs significantly
from the LN data model or when business logic must be used that is not included in an LN DAL. This chapter
describes a number of methods that can be used in such cases.

## Screen Scraping using the Application Function Server

‘Screen scraping’ can be used for implementing the Create, Change and Delete methods.
A Form Importer is available in the LN Studio to import the LN sessions as forms into the LN Studio. When the
form is available, it can be used to implement a BID component. This approach is called ‘screen scraping’,
because the business object data is not manipulated through the Data Access Layer, but through the session.
In LN, screen scraping is implemented through the function server, which offers a programming API on top
of the LN user interface sessions. This means that for tables of type ‘form’, the LN Implementation Generator
does not generate the normal (database-based) runtime, but a variant, which makes use of function server
to ‘enter’ data, save it, etc.
If a business interface offers other methods than Create, Change, Delete, or if one or two of these methods
must not be implemented through function server, the user must make use of an alternative business interface
implementation (refer to Alternative Business Interface Implementations on page 112).

### Using the Form importer

The Form Importer can be used to import the definition of an LN session into the LN Studio. For details on
the Form Importer and its usage, refer to the LN Studio online help.
Some specifics for LN:
•
The session code is used as the form’s identifier. In case of synchronized sessions (using a multi-occurrence
and a single-occurrence session), the Table.name will contain both session codes, separated by an
underscore. For example: ‘ppmmm0501m000_ppmmm0101s000’. This is also the case if a single session
is used for both the multi- and the single-occurrence screen. For example:
‘ppmmm0101m000_ppmmm0101m000’.
•
Just like a database table, a form must have a key (primary index) defined. This is needed to set the
corresponding fields for Read, Change and Delete. In case of synchronized sessions, the index will be
taken from the first session (which is the multi-occurrence session).
•
For a multi-occurrence session the session’s view fields must be known. These are defined in a special
index named ‘view’. In case of synchronized sessions, the view will be taken from the first session (which
is the multi-occurrence session).
•
Display-only fields are irrelevant in the form definition, because a screen scraping implementation can
only be used for the Create, Change and Delete methods.
•
Regarding interaction points, the form importer for LN does not make use of interaction points. At runtime,
questions in LN will get their default answer.

### Creating the BII

The LN Studio online help describes how to model using tables of type ‘form’. Additionally, the following
limitations must be taken into account for LN:
•
Only the Create/Change/Delete methods are supported for screen scraping BIIs. So no List/Show and no
other standard or specific methods are supported. A constraint check is done in the LN Implementation
Generator to enforce this.
•
The BOR Importer doesn't deliver form definitions or screen scraping settings. So the implementation
of existing BOR-based screen scraping implementations cannot be migrated in one step to the LN Studio.
Instead, the BID can be imported from the BOR and the Form Importer must be used to retrieve the
session information from LN. Then a new BII can be modeled in the in the LN Studio.
•
Unless specified otherwise in this chapter, the constraints for BOR-based screen scraping implementations
also hold for LN Studio screen scraping implementations.
•
Screen scraping can only be used for three types of LN sessions/forms: stand-alone sessions type 1
(single-occurrence), stand-alone sessions type 2 (multi-occurrence editable grid) and stand-alone sessions
type 3 (same as type 2, but having view fields). Processing sessions (type 4) cannot be used. Also so-called
‘multi main table sessions’ cannot be used.
•
Using text fields is unsupported. Also language-dependent text handling is unsupported for screen
scraping implementations.
•
So-called ‘segmented fields’ as used in some LN sessions cannot be modeled in the LN Studio.
•
Using sessions in ‘multi main table’ mode is unsupported.
•
At runtime, the processingScope of a request is limited to ‘business_entity’ and
‘business_entity_component’.
Note:
•
Using screen scraping will significantly slow down performance.
•
Hooks (including method hooks) can be used for screen scraping implementations. You can also use a
batch implementation for a method in a screen scraping BII.
•
Tables of type ‘form’ can be linked per component implementation. This means that it is possible to
implement one component through a normal table mapping, while implementing another component
through screen scraping. However, for a single component, database tables and forms cannot be
combined.
•
Interaction points are unused in the business object runtime. The interaction point and its default value
(if any) is handled automatically in the session. Consequently, if the interaction point’s default value in
the LN Studio differs from the default value as defined in LN, the latter will be used.

## Associated non-root tables

### Introduction

In the BII, multiple tables can be mapped to a single component. A component will always have one ‘root
table’. Non-root tables must always be related to another (root or non-root) table. The relations are defined
in the BII (there need not be any reference defined in the data model). Cycles or self-references are not allowed.
In the end, all non-root tables must be connected to the root table, either directly or indirectly.
Note:  Referential integrity tables are a different category. A referential integrity table must by definition have
a one-to-one relationship with the root table through their primary keys. Referential integrity tables are not
discussed in this section.
Multiple ways exist to link a non-root table to a component’s root table or to another non-root table. For the
impact on the List and Show methods, refer to the former section “Complex Mappings”. The Create, Change
and Delete methods are discussed in the following section. A number of examples are given.
Note that in all cases the implementation will behave as if the data in the non-root table is aggregated in the
component. If this is not the desired behavior, do not use a non-root table, but use an association relationship
to another business interface instead, or use hooks to implement the complex mappings.

### Linking Non-Root Tables

Non-root tables can be linked to other tables in the following ways.
Situation 1: direct mapping through identifiers.
Relationship between root and non-root tables - situation 1:
Identifying attributes/columns are shown in italics.
This is the situation that was supported already in Integration Studio 6.1. In this case, the non-root table is
really aggregated in the root table. A row in the root table will always exist for a component instance. A row
in the non-root table need not exist; it will exist if a price is set or if the table is marked as ‘mandatory’ in the
BII. If a component instance is deleted, then the non-root row is deleted first and then the root row is deleted.
Situation 2: association to non-root table using foreign key.
Relationship between root and non-root tables - situation 2:
The address is a typical ‘associated non-root table’ case. Compared to the previous situation, the relationship
direction has changed: the root table refers to the non-root table.
Note:  According to this model, a one-to-many relationship exists between the tables. A single Address row
can in theory be used in multiple Orders. However, if the Address is modeled as a non-root table, it will be
regarded as an aggregated object. That is: for each order that requires an address, a new address row is
generated, and that address is changed or deleted if the order is changed or deleted. Addresses won’t be
reused.
The BII must make sure that addresses are not reused. If the data can also be changed inside LN, the application
must also make sure that addresses are not reused. Otherwise unpredictable results will occur. For example,
if an address will be linked to multiple orders, if the Change method is used to change the address for order
1, the address for order 2 will accidentally be changed as well.
If you don’t want the Address to be created, changed and deleted automatically with the Order, do not model
the Address as a non-root table. Instead, model it as an associated business object, and/or handle the
address-related attributes in hooks.
Situation 3: association to root table using foreign key.
Relationship between root and non-root tables - situation 3:
Compared to the previous situation, the relationship direction has changed again: the non-root table refers
to the root table.
As shown in the picture, this situation has two variants: the non-root table identifier is either hidden or used
as an attribute in the BID. In the first case, the value must be generated. In either case, the implementation
(including hooks) must make sure that a one-to-one aggregation relationship is maintained: each order must
be in only one task.
Situation 4: association through non-key columns
Relationship between root and non-root tables - situation 4:
The root and non-root table are joined using the taskNumber. In this case the relation can have any direction:
refer from root to non-root table or from non-root to root table. For that reason no arrow is shown. Note
however that the direction must be defined in the BII!
The batchNumber requires a non-related attribute implementation in the BII. Its value must be generated by
the implementation when inserting a row on the Task table (during Create or Change).
Note:  The value of the attribute(s) that define(s) the relationship must be unique. So for each non-root table
row exactly one row exists in the root table, and for each root table row zero or one row exists in the non-root
table.
Aside
The following picture shows a situation without a relation between root and non-root table. This situation is
not possible, because we will never be able to determine which non-root row belongs to the root row.
Relationship between root and non-root tables - prohibited scenario:
This situation is unsupported, because although no reference needs to be defined in the data model, a join
relationship must always be defined in the BII. If multiple tables are linked to a component without such a
relationship being defined, then the implementation will not work for either List/Show or Change/Delete
methods. For example, a List/Show query will result in the so-called Cartesian product, containing duplicate
order numbers, because every task row is joined to every order row. And when changing the date attribute,
we won’t be able to find the row in the Task table if no join is specified.
For example, when first creating an Order having orderNumber 1 and taskNumber 100, and then creating an
Order having orderNumber 2 and taskNumber 200, the database will contain:
Task
Order
100
1
200
2
But since the relationship is undefined, a List will result in four instances (Cartesian product). We don’t know
whether task 100 or task 200 is related to order 1. And when changing the date attribute for order 1, we don’t
know what task row to change.
Constraints
In addition to the constraints for the situations as mentioned above, the following general limitations must
be taken into account:
•
It is not allowed to update an attribute that is mapped to an identifying column on the root table of the
component.
•
The identifying attributes of all non-root tables have to occur as attribute implementations in the
component implementation (either linked to attributes or determined via calculations). Otherwise it is
impossible to create, change or delete an instance.
•
It is allowed to update an attribute that is mapped to an identifying column on a non-root table, but only
if the application allows a row to be deleted and a new row to be created in that case.

## Alternative Business Interface Implementations

### Overview

A developer can define alternative BIIs for a single BID. This is especially relevant for screen scraping
implementations. A common situation is that the List and Show are mapping to database tables, while the
Create, Change and Delete methods map to forms (more specifically, tables of type ‘form’).
Alternative combinations are possible. For example, the Delete may go through the standard logic on the
table as well. Or it may be implemented using an on execute hook, in which case it will fit in either of both
BIIs.
Note that alternative implementations can also be used for other situations than implementations having
tables of type ‘form’.
Constraint
An alternative method can only be defined for a complete method. So you cannot implement the Change for
the Order component in BII X and for the OrderLine component use an alternative BII Y.
Model
The way to model this in the Integration LN Studio is as follows:
•
Use a single BID. Create a public BII for that BID. In fact, the ‘main’ BII for a BID does not need to be public;
it can also be protected. If the main BII is a protected implementation, then the BII name must match
the BID name. Anyhow, there will always be only one main BII for a BID, having zero to many alternative
BIIs. Create an additional protected (or private) BII for the same BID. Whether a BII is public is modeled
using the ‘visibility’ property on the BII.
•
For those methods that need a different component or attribute mapping, use the protected BII. Implement
the methods in that BII.
•
In the public BII, create a method implementation for each method. Part of the methods can be
implemented directly in the same BII. For example by creating on execute hook for specific methods or
by using a default implementation for standard methods. For the methods that are implemented in the
protected BII, the public BII will have a method implementation that simply refers to the protected BII.
This is done using the alternativeBusinessInterfaceImplementation property on the
MethodImplementation.
The public BII must contain method implementations for each method that is supported; the protected BII
only needs to implement the methods that are needed there. However, it is not forbidden to create additional
protected methods in that BII.
For example:
Protected BII Method Implementation
Public BII Method Implementation
BID Methods
Create
Create -> referring to alternative imple-
mentation in protected BII
Create
Change
Create -> referring to alternative imple-
mentation in protected BII
Change
Delete
Create -> referring to alternative imple-
mentation in protected BII
Delete
(not implemented)
List, standard implementation
List
(not implemented)
Show, standard implementation
Show
(not implemented)
DoSomething, on execute hook
DoSomething
Basically no restriction exist as to which methods are implemented in which BII (except for the constraints
as listed below). You can also choose to implement the List and Show in the protected BII and refer to those
implementations from the public BII, and implement the other methods in the public BII.
Additionally, you can create multiple alternative BIIs for a single BID.
Constraints
The LN Studio user interface validates the following:
•
BIIs being used as alternative implementations are protected (or private). In other words, the can only
be (a maximum of) one public BII for a BID. This restriction is needed because a public implementation
will use the BID name for the business object name. If multiple public implementations are made, their
business object names will clash.
•
Method implementations that refer to an implementation in an alternative BII are only implemented for
the top-level component. You can say the method has processing order ‘batch’ in the main BII. This is
necessary to avoid that the orchestration when executing a method becomes too complex. The public
layer will hardly be able to manage the method as a whole if some components are implemented in the
same BII and other components in an alternative BII. An alternative method can only be defined for a
complete method. You cannot implement the Change for the Order component in BII X and for the
OrderLine component use an alternative BII Y.
•
For one method there must not be a loop in the implementations. BIIs must not refer to each other
(directly or indirectly) for the same method. For the LN implementation generator it doesn’t matter, but
at runtime the method will not respond.
•
Alternative BIIs are based on the same BID as the public BII. You cannot use a protected BII from another
BID as an alternative BII. (Or at least, if a BII from another BID must be used then the interface in the BIDs
must be the same for that method.)
Additionally, the following constraints must be taken into account for LN:
•
If the Change method exists in a BII then that BII must have Create and Delete as well, at least, if the BID
has more than one component. Additionally, if the Change method implementation does not have an
alternative BII then the Create and Delete method implementations must also not have an alternative
BII.
•
An alternative BII cannot be public. Only the main BII can be public. For a public BII the BID name will be
used as the business object name in LN; for protected/private BIIs the BII name will be used.
LN Implementation Generator
When generating the runtime for a BII having one or more alternative implementations, the following happens.
Each implementation is generated separately. So the main BII can be generated independent of the alternative
BII and vice versa. Note however that the public BII will not work properly until the used alternative BIIs are
also generated.
Consequently, you will get a business object in LN for each BII: a lookup entry is created per BII (a single public
one and one or more protected ones). Each implementation has its own implementation identifier. A separate
set of libraries (public and protected) is generated for each BII. This is needed because the implementation
will differ, so the setters, getters, etc. will differ.

## Using Multiple Implementations

### Introduction

It is possible to create multiple business interface implementations for a single business interface definition
in one LN environment, within the same version. For example:
A BID ‘X’ exists. Three BIIs are defined for this BID: a public ‘X’, a protected ‘Y’ and a protected ‘Z’. The X
implementation is nothing but an interface that forwards requests to Y and Z. Depending on the value of an
attribute X.type, either the Y or the Z implementation is used.
To support this, the following is done:
In LN a single name exists for each business object. Usually this is the BID name. The business object name
is used in the lookup and it is the top-level node in the data area. However, if a protected business object is
generated, the BII name is used as the business object name.
Note:  The user must make sure that in that case the BII name is unique; it must not clash with an existing
BID name.

### How to Model

The following figure explains how most methods are handled.
Y and Z do have lookup entries, but they will not be invoked from the outside, because their names do not
match existing BID names. Requests for X are forwarded to Y or Z (or both, depending on the method).
Y uses the BII name ‘Y’ as its business object name. It also uses this name for its top-level component. So it
doesn’t use the name ‘X’ as defined in the BID. In the same way Z uses ‘Z’ as its name, not ‘X’.
The following figure shows the flow for the PublishEvent() and ShowAndPublishEvent() methods:
The basic idea for the event handling is as follows:
•
Application events are handled in X. This means X also contains the subscription for application events.
The application can use the PublishEvent or ShowAndPublishEvent from Y or Z, but in that case Y and Z
will do nothing else than forward it to X. The application can also use the PublishEvent from X directly.
However, the ShowAndPublishEvent for X usually will not work, because the business interface
implementation for X does not have a mapping to tables.
•
Standard events (create, change, delete) are handled in Y and Z. This is needed, because the publisher
uses the mapping to tables and columns to detect the events.

### Example for Event Publishing

The following is an example using a public business object implementation X and a protected business object
implementation Y. Note that multiple protected implementations can exist; they will be handled in the same
way.
The following picture explains how the subscription is handled.
The following picture explains how the event publishing works based on the subscriptions shown above. The
following flows are included in the figure:
•
A: Publisher for standard events. For standard events (in this case, create) a publisher is running for Y.
This service uses the Show() and PublishEvent() methods from Y.
•
B: PublishEvent from the application on Y.
•
C: ShowAndPublishEvent from the application on Y.
•
D: PublishEvent from the application on X.
Note that the ShowAndPublishEvent() can be done only for Y. It is unavailable for X, because X itself does not
have an implementation (mapping to tables).
The solution works because for specific events from ShowAndPublishEvent() and standard events from the
publisher, no filtering and selection is done in X. The event is simply published, because the filtering and
selection are already done and the destination is already determined. For Y, the postfiltering is unused. Instead
the filter and selection from the subscription are included in the Show request as used by the Publisher and
the ShowAndPublishEvent implementation

### Required Method Hooks

### Introduction

The following describes the required logic for the on execute hooks.
Note:  Error handling is limited in the example code, to keep the basic logic clear. For the same reason
subfunctions are used. Note that these are non-standard functions, which can only be used if they are
implemented in a library (or a define inside the hook).
Helper Methods
To be able to easily forward a request to another business object, the following assisting methods are available:
•
replaceBdeNameInRequest()
•
replaceBdeNameInResponse()
•
removeStandardEventsFromRequest()
•
getRequest()
For details, see Assisting Functions on page 73.
SubscribeEvent
The on execute hook for the SubscribeEvent of BII X contains the following code:
#pragma used dll oppmmmbl002sb00 | business object Y
#pragma used dll oppmmmbl003sb00 | business object Z
#define CHECK_RET(retval, ...)
^  if retval <> 0 then
^   dal.set.error.message(…)
^   return(DALHOOKERROR)
^  endif
long requestY  | request xml for Y
long requestZ  | request xml for Z
long responseY | response xml from Y
long responseZ | response xml from Z
long resultY   | result xml from Y
long resultZ   | result xml from Z
boolean anyEventActionLeft | whether request contains any non-standard events
long retl    | return value to be checked
long duml   | dummy variable
| forward request to Y
retl = replaceBdeNameInRequest(i.request, “Y”, requestY)
CHECK_RET(retl)
retl = ppmmm.bl002sb00.SubscribeEvent(requestY, responseY, resultY)
duml = xmlDelete(requestY)
if retl = 0 then
duml = xmlDelete(responseY)
else
o.result = resultY
o.response = 0
dal.set.error.message(…)
|* Failed to execute SubscribeEvent for Y which implements X
return(DALHOOKERROR)
endif
| forward request to Z
retl = replaceBdeNameInRequest(i.request, “Z”, requestZ)
CHECK_RET(retl)
retl = ppmmm.bl003sb00.SubscribeEvent(requestZ, responseZ, resultZ)
duml = xmlDelete(requestZ)
if retl = 0 then
duml = xmlDelete(responseZ)
else
| limitation: the request for Y already succeeded; we must merge resultZ into
| the response information area instead?
o.result = resultZ
o.response = 0
dal.set.error.message(…)
|* Failed to execute SubscribeEvent for Z which implements X
return(DALHOOKERROR)
endif
| determine request for default handling of X
retl = removeStandardEventsFromRequest(i.request, anyEventActionLeft)
| note: strictly speaking we are not allowed to change input parameter i.request,
| but we cannot avoid this here
CHECK_RET(retl)
if anyEventActionLeft then
| note: must not do this if no event actions left, because then we will get a
| subscription for all standard event actions on X, which is incorrect!
io.default = true   | to make sure a subscription is created for X for specific
events
else
| we are ready
o.response = xmlNewNode(“SubscribeEventResponse”)
endif
return(0) | OK
Y and Z will get the default implementation for SubscribeEvent().
UnsubscribeEvent
The implementation for the UnsubscribeEvent() is comparable to the implementation for SubscribeEvent(),
but a bit simpler. The on execute hook for the UnsubscribeEvent of X contains the following code:
#pragma used dll oppmmmbl002sb00 | business object Y
#pragma used dll oppmmmbl003sb00 | business object Z
long retl    | return value to be checked
long duml   | dummy variable
retl = ppmmm.bl002sb00.SubscribeEvent(i.request, responseY, resultY)
retl = ppmmm.bl003sb00.SubscribeEvent(i.request, responseZ, resultZ)
duml = xmlDelete(responseY)
duml = xmlDelete(responseZ)
if resultY <> 0 or resultZ <> 0 then
o.result = combine.results(resultY, resultZ)  | to be defined; unavailable in
standard
duml = xmlDelete(resultY)
duml = xmlDelete(resultZ)
dal.set.error.message(…)
return(DALHOOKERROR)
else
o.result = 0
io.default = true   | to make sure the subscription is removed for X!
| Limitation: if no subscription was created for X (because
| the subscription didn’t contain any specific events), a result
| will be returned even through the method succeeded
return(0) | OK
endif
Y and Z will get the default implementation for UnubscribeEvent().
PublishEvent
X will get the default implementation for PublishEvent().
The on execute hook for the PublishEvent in Y contains the following code:
#define CHECK_RET(retval, ...)
^  if retval <> 0 then
^   dal.set.error.message(…)
^   return(DALHOOKERROR)
^  endif
long request  | PublishEvent request for business object X
long retl    | return value to be checked
long duml    | dummy variable (PublishEvent does not return an error value)
retl = replaceBdeNameInRequest(i.request, “X”, request)
CHECK_RET(retl, ...)
retl = exec_dll_function(“oppmmmbl001sb00”, “ppmmm.bl001sb00.PublishEvent”,
duml, request, o.response, o.result)
| We must dynamically invoke this method, because Y is generated
| from the Business Studio before generating X, so a direct invocation
| of X from Y will not compile
| Note: PublishEvent never returns an error value (instead it publishes an error
message if needed)
| so we only need to check whether the load and exec was successful
CHECK_RET(retl, ...)
duml = xmlDelete(request)
return(0) | OK
The implementation for Z is comparable to Y
OnEvent
The OnEvent implementation for X is as follows:
#pragma used dll oppmmmbl002sb00 | business object Y
#pragma used dll oppmmmbl003sb00 | business object Z
#define CHECK_RET(retval, ...)
^  if retval <> 0 then
^   dal.set.error.message(…)
^   return(DALHOOKERROR)
^  endif
| implementation is incomplete; see note below
long request  | OnEvent request for business object Y or Z
long retl    | return value to be checked
long duml    | dummy variable (PublishEvent does not return an error value)
type = getTypeFromRequest(i.request)
on case type
case “type1”:
retl = replaceBdeNameInRequest(i.request, “Y”, request)
CHECK_RET(retl, ...)
retl = ppmmm.bl002sb00.OnEvent(request, o.response, o.result)
duml = xmlDelete(request)
CHECK_RET(retl, ...)
return(0) | OK
| no break because of return
case “type2”:
retl = replaceBdeNameInRequest(i.request, “Z”, request)
CHECK_RET(retl, ...)
retl = ppmmm.bl003sb00.OnEvent(request, o.response, o.result)
duml = xmlDelete(request)
CHECK_RET(retl, ...)
return(0) | OK
| no break because of return
default:
o.response = 0
o.result = 0
dal.set.error.message(…)
return(DALHOOKERROR)
endcase
Note:  The OnEvent has the same issue as the Change method, in case the type is changed or unavailable.
See the following section Other Methods.
The OnEvent implementation for Y and Z can be the default one.
Other Methods
For Create, Change, Delete and comparable specific methods, the implementation for X is comparable to
OnEvent(). But note that those are not processing scope ‘batch’ methods, so the request is not an input
parameter for the on execute hook, but it must be retrieved using getRequest().
Note:
•
Issue for Change: if the type is changed, the Change request is sent to the wrong implementation (i.e. the
implementation that does not yet contain the object instance).
Solution: try to change Y, if that fails, Show Z, merge Show response and Change request and send as a
create to Y.
•
Issue for Change: the type may not be included in the request (will not occur in practice if the type is in
the top-level component, because all attributes must always be available for the top-level).
Issue for Delete: we never know the type from the request.
Solution: try both and at least one must fail.
The ‘batch’ processing scope can also be used for the List and Show methods. For List, Show and specific
comparable methods, both Y and Z must be invoked. For List, both responses must be merged, but for Show,
only one business object will return a response; that response can be used. Additionally, for both methods a
replaceBdeNameResponse(response, “X”, o.response) must be done.
