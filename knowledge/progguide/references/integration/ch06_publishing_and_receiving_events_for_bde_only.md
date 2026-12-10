# Publishing and Receiving Events for BDE only

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

## Introduction

### Overview

When subscribing to one or more standard events (create, change, delete) in LN, a publisher is started that
will detect the events based on the audit trail and will publish the corresponding event messages.
When subscribing to specific events, the subscription is stored in LN and the publisher will be running, but
in fact the subscription is passive. The publisher will not pick up anything until an event triggered from the
application.
Events can be published either based on the audit trail or from the LN application.
The following methods exist to initiate an event from the LN application:
•
Using the standard PublishEvent method. In that case the application is responsible for building the
request (XML) in accordance with the BDE interface definition. See following section “PublishEvent”.
•
Using the ShowAndPublishEvent method. In this case the application can initiate the event at business
object or component level simply by specifying the values for the identifying table columns. The business
object runtime will take care of collecting the required data, building the request XML and invoking the
PublishEvent method to do the actual publishing. For details, see following section
“ShowAndPublishEvent”.
•
Using the ShowAndPublishStandardEvent method. This method is available to publish standard events
from the application in addition to (or instead of) publishing them based on the audit trail. This method
is comparable to ShowAndPublishEvent, but it cannot be used for application-specific events, but for
standard events (create, change, or delete) only. Note that also the PublishEvent method can be used
to publish standard events. For details, see following section “ShowAndPublishStandardEvent”.
In theory, the PublishEvent, ShowAndPublishEvent or ShowAndPublishStandardEvent can be invoked from
any script or library in the application. Logical places to implement the invocation are for example the data
access layer (for events that are related to database changes or execution of a business method) or the user
interface script (for events that are linked to a specific form command, for example).
When LN acts as an event consumer, incoming events are processed through the OnEvent method.

### Transactional Event Publishing

Publishing from the LN application is transactional. This means the publishing is done within a database
transaction. The actual publishing is postponed until the end of the transaction. If the transaction is committed,
the publishing is done. If the transaction is aborted, the publishing is not done.
When PublishEvent or ShowAndPublish(Standard)Event is invoked from the application, first the subscription
is checked. If a subscription exists for the specified business object and
eventAction, then the request is stored in a queue. The enqueuing will only be effective if the transaction is
committed by the application. In case of an abort, nothing will be published.
A publisher process is not only running in case of a SubscribeEvent on standard event actions, but for all event
actions (also when the standard publishing process is suppressed in an on execute hook for SubscribeEvent).
The publisher does not only check for standard events as logged in the audit trail, but also for application
events from the queue. The events from both sources are sequenced correctly. Technically, the audit trail
facility is reused for the application events, so the time each application event gets a commit time and a
transaction ID.
This approach has a number of advantages:
1
When publishing inside a transaction, the event will not be published if the application’s database
transaction is aborted.
2
All events (from PublishEvent, from ShowAndPublish(Standard)Events and from the standard audit trail
entries) are sequenced correctly.
3
The performance impact for the application is limited, because the aggregation and publishing of events
is done ‘offline’.
Note:  This means that PublishEvent PublishEvent, ShowAndPublishEvent and ShowAndPublishStandardEvent
must always be invoked from the application inside a database transaction. So a retry point must be set
before publishing and a commit or abort must be done afterwards. This must be the same application
transaction that actually initiates the event. For example, if an Order row is changed and an event is published
because of that, these must be in the same transaction scope. This way, an event is only published if the
corresponding database change succeeds.
Identifier Mapping
For both application-based publishing and audit-based publishing, it is important that the component and
table identifiers are mapped correctly.
If a table mapping is defined for a component, then the component identifiers must be mapped to the root
table identifiers and vice versa.
For application-based event publishing using one of the ShowAndPublish methods, if a component is not
mapped to a table, but calculated identifiers exist then the component identifiers must be mapped to the
internal identifiers and vice versa.
Testing
For testing and troubleshooting an event publishing implementation, refer to section Testing on page 38.

## Audit-Based Publishing

By default, standard audit-based publishing is available for BDE implementations. This means that database
actions on relevant table columns are translated to Create, Change and Delete events on the business object.

### Impact on the BII

In case standard events from LN are published audit-based, you must take the following into account when
modelling a BII.
Changes on business object instances in LN are only detected if they correspond to changes on one or more
LN table columns. This means that to use the standard event publishing, at least one business object
component must be mapped to a database table.
Regarding calculated attributes please note the following.
Calculations as modeled in the BII are used for standard event publishing. The assumption is that the calculation
is modeled completely. So if we ‘set’ the relevant attribute implementations that are mapped one-to-one on
table columns, and we subsequently ‘get’ the public attribute that is mapped to those attribute
implementations, we must get the right value.
Consequently, change events may not be detected if 'work-arounds' using hand-crafted code is implemented,
such as:
•
Coding calculation logic in the wrong place in the BII hooks.
•
Using values from other table columns or attributes that are not defined as ‘used attributes’.
•
Using an attribute that is mapped to nothing, but in the implementation code does select data from the
business object's table(s). For example, for an order line attribute, program an SQL query on the order
header table to calculate the value, or invoke an existing library function that does something like that.

### Application Events

The audit-based publishing will only publish standard events (create, change or delete). In case the
PublishEvent method is available and this method must be able to publish application (business object-specific)
events, then the generation of those events must be implemented in the application. This is explained in the
following sections.
There may be other reasons for not using the standard audit-based publishing. For example, if the table
mapping is incomplete (on get, on set or on execute hooks are used instead), or if you need to publish more
events or less events than the number of database actions. The publishing of standard events from the
application is also discussed in the following sections.

## PublishEvent

### Public Method

The PublishEvent method is available in the public library. The method name is <prefix>.PublishEvent.
The input/output for this method:
•
Input request (long): xml containing the PublishEvent request. Include the control attributes and data
area in accordance with the BDE standard. In the data are, include the complete business object instance
where possible. From the application point of view it may be sufficient to only include an identifier (such
as an order number). But that means that no filtering can be applied on any other attributes or
components.
•
Output response (long): xml containing the response. Because the error handling is done inside the
PublishEvent method, it will only contain a single ‘PublishEventResponse’ node. It must be cleaned up
using xmlDelete() after invoking the method.
•
Output result (long): xml containing the result. Because the error handling is done inside the PublishEvent
method, it will always be empty.
•
The return value will always be 0.

### Example

If the public library of a business object is ppmmmbl999sb00 then the interface is as follows:
long ppmmm.bl999sb00.PublishEvent(long i.request, long o.response, long o.result)

### Specifications

The following happens when invoking the PublishEvent() method:
1
If no subscription exists for the business object then nothing is done. Otherwise the following steps are
executed.
2
The request is enqueued. After committing the transaction, the request is picked up by a publisher
process, which publishes the event, if it matches the subscription filter.
Note:
•
PublishEvent can be used for both standard events (create, change or delete) and application-specific
events.
See also section How to Implement this in the Application on page 101.
•
In the event being published, actionType elements can be used. Any actionType values can be used.
However, in case of standard actionTypes such as create, change and delete, the developer is responsible
for using action types that are valid and match the specified eventAction.
•
The method must be called from within a database transaction.
See section Introduction on page 93.
•
After invoking the method clean up this request xml and response xml using xmlDelete().

### Transactional Event Publishing

If an on execute hook is linked to the PublishEvent, this hook is executed immediately within the user
transaction (without enqueuing first). If io.default is set to true, the event is enqueued after executing the
hook. The hook is not executed twice for that event.
Background:
It is not possible to first check the subscription and enqueue, because we don’t know what is coded in the
hook. For example, the hook may write to a table, thus requiring a database transaction context (which the
publisher process does not have). Or the hook may change the contents of the event before executing the
default process, so we cannot check the subscription before invoking the hook. Or the hook may contain
subscription-independent actions, so again we cannot check the subscription before invoking the hook.
This implies that a PublishEvent hook is not always executed at the same moment:
•
If the application invokes PublishEvent directly, the hook is invoked inside the application transaction.
(No queuing is done.)
•
If the application invokes ShowAndPublish(Standard)Event, the event is first queued, so the PublishEvent
is invoked asynchronously, outside the application transaction and application context.
Events from ShowAndPublishEvent and ShowAndPublishStandardEvent are also published through
PublishEvent. However, in that case the publishing will immediately be done; it will not be enqueued and
dequeued a second time.

## ShowAndPublishEvent

Note:  Using the ShowAndPublishEvent method it is not possible to generate standard events (create, change,
delete). Use ShowAndPublishStandardEvent on page 100 instead.

### Protected Method

To publish application events, a method is available in the protected library.
The method name is <prefix>.<component>.ShowAndPublishEvent().
The first argument of this method is a string indicating the event action. For example: “approve” or “cancel”.
The other arguments (at least one) contain the values for the attribute implementations that represent the
root table’s key columns.

### Example

Let’s assume that an Order business object exists. The protected layer is implemented in library
ppmmmbl999st00. The root component maps to table ppmmm999.
Primary key of table ppmmm999 is otyp, orno. The business object has two attribute implementations for
these columns: orderType and orderNumber. The public identifier is orderID, which is calculated from
orderType and orderNumber.
In that case the method will be:
ppmmm.bl999st00.Order.ShowAndPublishEvent(
const      string        i.eventAction,
domain     ppmmm.otyp    i.orderType,
domain     ppmmm.orno    i.orderNumber
[boolean      i.instanceAvailable,
const      string        i.actionType])
Input:
•
The i.eventAction can be any string (as long as it matches the BDE standard for event actions), except
one of the standard event actions (“create’, “change”, “delete”). It must always be filled.
•
The parameter(s) after i.eventAction are the internal identifiers for the object or component instance to
be published. In this example, two parameters are used. The implementation of this method will determine
the value for the orderID based on the second and third input parameters and then it will build and
publish the corresponding event.
•
i.instanceAvailable: optional, true if unspecified; if false, only identifiers are included in the event message
and the Show method is unused; this must only be set to false if the instance is unavailable so the Show
will fail!
•
i.actionType: if empty (or unspecified) no actionTypes are set, if filled this action type will be used for the
component instance and all other component instances (parents/children) will get action type ‘unchanged’.
If the method is invoked as follows:
ppmmm.bl999st00.Order.ShowAndPublishEvent(
“cancel”,
ppmmm.otyp.purchase, “123”)
then the following event is published, for example:
<EventMessage>
<ControlArea>
<eventEntity>Order</eventEntity>
<eventAction>cancel</eventAction>
<eventTimeStamp>2007-01-16T10:56:38Z</eventTimeStamp>
<eventSupplier>LN Company 590</eventSupplier>
</ControlArea>
<DataArea>
<Order>
<orderID>PUR_00123</orderID>
<orderDate>2007-01-10T10:56:38Z</ orderDate >
<Line>
<orderLineNumber>1</orderLineNumber>
<item>100</item>
<quantity>12</quantity>
<price>9.99</price>
<orderedQuantityValue>100</orderedQuantityValue>
</Line>
<Line>
<orderLineNumber>2</orderLineNumber>
<item>200</item>
<quantity>1</quantity>
<price>39.95</price>
</Line>
</Order>
</DataArea>
</EventMessage>

### Specifications

The following happens when invoking the ShowAndPublishEvent() method:
1
If no subscription exists for the business object then nothing is done. Otherwise the following steps are
executed.
2
The request is enqueued. After committing the transaction, the request is picked up by a publisher
process, which executes the next steps.
3
The public identifying attribute value(s) are determined based on the protected identifier.
4
The Show method is invoked to retrieve the object instance. The filter and selection as specified in the
subscription from the event consumer are used. If the object instance does not match the filter then
nothing is published.
5
The PublishEvent() method is invoked to do the actual publishing, depending on the existing subscription.
Note:
•
Error handling: The method will not fail and consequently will not return an error. Instead, if an error
occurred the message is published to the error handler that is linked to the destination. For example, if
the specified identifying values can not be translated to a valid public identifier, or if the Show invocation
failed. If the environment (or package combination) does not contain an Adapter for LN or if it contains
a version that does not support event publishing then a log entry is written in the $BSE/log directory.
•
The method must be called from within a database transaction.
See section Introduction on page 93.
•
Every business object that has a PublishEvent() method also has a ShowAndPublishEvent() method. The
ShowAndPublishEvent() must not be modeled in the LN Studio and cannot be customized. You cannot
define method hooks, for example.

### Using ShowAndPublishEvent for Subcomponents

A ShowAndPublishEvent() method can also be used for subcomponents. For example:
ppmmm.bl999st00.OrderLine.ShowAndPublishEvent(
const      string         i.eventAction,
domain     ppmmm.otyp     i.orderType,
domain     ppmmm.orno     i.orderNumber,
domain     ppmmm.line     i.lineNumber)
When invoking ShowAndPublishEvent() for a subcomponent, then the following component instances are
included in the event message: the specified component instance, all its children, grand children etc., and
its parent, grand parent etc. Siblings of the specified components and of its parents are not included.
For example, for a business object consisting of three levels:
•
ShowAndPublishEvent on order X: include orders X and all order lines of X and all sub lines of those order
lines (depending on selection and filter, of course).
•
ShowAndPublishEvent on order X line 1: include order X and order line 1 and all sub lines order line 1
(depending on selection and filter, of course). So order line 2 etc. are not included.
•
ShowAndPublishEvent on order X line 1, sub line 3: include order X and order line 1 and sub line 3
(depending on selection and filter, of course). So order line 2 etc. are not included and also sub line 1, 2
and 4 of order line 1 are not included.

## ShowAndPublishStandardEvent

## Introduction

It is possible to publish standard events (create, change, or delete) from the LN application.
Normally, when receiving a SubscribeEvent request that includes one or more standard event actions (create,
change, or delete), auditing is switched on for the business object’s database tables. The audit trail is
automatically populated, so standard events need not be published from the LN application. A publisher will
be running to pick up the database changes and publish the corresponding events.
Note that in some cases change events cannot always be detected from the audit trail. For example, if the
business object, or some of its subcomponents, are not directly related to LN tables. In such cases, the use
of a publisher based on the audit trail for the business object tables can be suppressed. This can be configured
in the BII (more specifically, in the on execute hook for the SubscribeEvent method).
Some examples:
•
If the BII specifies that no standard publisher must be started for any standard events, the subscription
is simply stored and the publisher will wait only for application events. to arrive. Consequently, all
standard events must be generated from the LN application.
•
If the BII specifies that no standard publisher must be started for the standard ‘change’ event, and a
subscription arrives for ‘create’, ‘change’ and ‘delete’ events, then a standard publisher will be started
only for the ‘create’ and ‘delete’ events, and the ‘change’ event must be published from the LN application.
This chapter explains how this must be configured (programmed). How to Model this in the BII on page 101
explains how to model the business interface implementation in the LN Studio. How to Implement this in the
Application on page 101 explains how to implement the publishing of standard events in the application.

### How to Model this in the BII

### Specifications

In the implementation for the SubscribeEvent method, the business object developer can indicate if standard
events originate from the application instead of from the audit trail. This is done through a helper method
called suppressStandardPublisher(), which can be used in the on execute hook for the SubscribeEvent method.
For details, refer to section Assisting Functions on page 73.

### How to Implement this in the Application

Using PublishEvent
When publishing standard events through PublishEvent, make sure that the event message matches the BDE
standards. For example:
•
For eventAction create: all component instances are included, and for each component, all attributes
are included
•
For eventAction change: changed (or created or deleted) component instances are included in the
message, including their parents. For each component, all attributes are included. If a component is
created, deleted, or unchanged, the actionType attribute is set accordingly.
•
For eventAction delete: only the top-level component is included, and it contains only identifying attributes.
Regarding filtering, see Filtering Notes on page 102.
Using ShowAndPublishStandardEvent
The interface for publishing standard events from the application is the protected
ShowAndPublishStandardEvent() method. This method is comparable to the ShowAndPublishEvent() method
(see former section, “ShowAndPublishEvent”), except that the event action is not specified, but the action
type at component level is specified.
The interface is as follows:
ppmmm.bl999st00.OrderLine.ShowAndPublishStandardEvent(
const      string         i.actionType,
domain     ppmmm.otyp     i.orderType,
domain     ppmmm.orno     i.orderNumber,
domain     ppmmm.line     i.lineNumber)
The action type is the action for the component. It must always be filled; allowed values are “create”, “change”
and “delete”. The event action is not specified explicitly. Instead it is derived from the action type. In this case
(because OrderLine is a subcomponent) action type create, change or delete will result in an event having
eventAction ‘change'. For a top-level component, the event action will automatically be the same as the
action type.
Note:  Be aware that a ‘create’ or ‘delete’ on a non-root table row must be published as a ‘change’ on the
component. An action on a non-root table does not create or delete the component instance, because the
corresponding row on the root table is not created or deleted.
In case of a delete action, only the specified component instance and its parent(s) are published. No deleted
child components are published. (We can try to read and add children using action type 'delete'; but that is
not logical. It will mean that the event is inconsistent with the Show response!)
In case of a change action, only the specified component instance and its unchanged parent(s) are published.
No unchanged (or changed) child components are published.
In case of a create action, any subcomponents of the specified component instance are also published having
action type 'create'.
Limitation: you cannot publish changes on multiple component instances together (for example a change of
two order lines, or a create on order line 1 + delete on order line 2).
Note:  The ShowAndPublishStandardEvent() cannot be used for specific events (such as ‘approve’). The
ShowAndPublishEvent() method cannot be used for standard events (‘create’, ‘change’ or ‘delete’).
Regarding filtering, see Filtering Notes on page 102

### Filtering Notes

At runtime, event messages are filtered based on the filter as specified in the SubscribeEvent request. However,
in case of standard events, filtering can be a problem for two reasons:
•
In case of change or delete events, the event being sent does not contain the complete object including
its subcomponents. For delete events, only the identifying attributes from the top-level component are
included. For change events, only changed (or created or deleted) components instances and their
parent(s) if any are included.
•
In case of delete events, the corresponding object or component instance is unavailable, so filtering
cannot be done unless only identifying attributes are involved.
For example, when filtering on OrderLine.item = “X”, we cannot apply the filter in case of a delete or change
on the Order (header).
For PublishEvent and ShowAndPublishStandardEvent the filtering is done as follows:
•
For eventAction ‘delete’, no filter is applied.
•
For eventAction ‘change’:
•
For PublishEvent no filter is applied.
•
For ShowAndPublishStandardEvent, no filter is applied if actionType ‘delete’ is used on any
component instance. If actionType ‘delete’ is not used, filtering is done.
•
For eventAction ‘create’, the filter is always applied.
If the filter is not applied, the event is always published if a subscription exists. In those cases the event
consumer may receive irrelevant events.

## OnEvent

### OnEvent Method

For the OnEvent method, a default implementation is available for:
•
standard event actions (create, change, delete);
•
specific event actions, in which case the request is forwarded to the corresponding method (unless a
different implementation is coded in the OnEvent on execute hook).
For example, a ‘change’ event is by default processed by invoking the ‘Change’ method, and an ‘approve’
event is by default processed by invoking the ‘Approve’ method.
No default implementation is available for ‘list’ events currently. Note that such events cannot be handled
by the List method.
Note that the default implementation for handling of create events may be a problem in case of generated
data. For example, if an order number is automatically generated in the Create method, but a create event
is received from another application which already contains an order number, the order number from the
event is unused. This means the corresponding orders in the applications will have a different number. If you
need to avoid this, handle the create event in the on execute hook for the OnEvent method.

### Using Action Types in OnEvent

Standard ‘Change’ events and specific events may contain ‘actionType’ attributes to indicate the action (such
as ‘create’, ‘change’ or ‘delete’) for a component instance.
The OnEvent method doesn’t check any incoming actionType. In the OnEvent method (which always is a
batch method), the request is forwarded to one or more other methods, either by the on execute hook or by
a standard mapping from eventAction to method name.
In the underlying method, the action types must be checked. If it is a standard Create or Delete method, action
types are ignored. If it is a standard Change method, action types are handled as usual for the Change method.
If it is a specific method, action types are handled as just like any other qualifier attribute. Just like any other
method arguments, a qualifier attribute will be regarded as input and/or output for the method hooks (before
execute, on execute or after execute) if it is specified as input and/or output for the method implementation.
