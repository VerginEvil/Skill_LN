# Implementing OAGIS BODs for LN

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

Caution:  With Enterprise Server 8.4.2, BOD-related functionality is not generally available. Do not create
BODs or BOD-based integrations without prior written consent from Infor. No support will be given on the
use of BODs (unless agreed otherwise).
The LN Studio is used to create business interface implementations for LN. In addition to BDE implementations
also BOD implementations can be created.
BOD implementations differ from BDE implementations with respect to the offered methods. BOD
implementations are able to receive and publish BODs, while BDEs use a request-response paradigm and
offer standard methods such as Create, Change, Delete, List and Show. However, BOD implementations are
very similar to BDE implementations with respect to the noun part (the data structure of components and
attributes) and with respect to the technical implementation in LN.
This chapter explains how to create business interface implementations for handling BODs in LN:
•
Overview on page 126 provides an overview of the way BODs are handled in LN.
•
Modeling and Implementation on page 128 describes how to model the business interface for a BOD using
the LN Studio.
•
Publishing BODs from the LN Application on page 140 explains how to publish BODs from the LN application.

## Overview

### Supported Message Flows

The following message flows are supported in LN:
When an error occurs and no ConfirmBOD is published (and the error is also not reported back to the sending
LN application), an error message is published.
Note:  The Get/Show cycle is currently unavailable. You cannot send or receive Get BODs or Show BODs in
LN.
Each LN company is an application instance in the network. It will have its own connection point to ION. An
application instance can be the owner for a specific object or object instance. In that case it is called ‘system
of record’ (SOR). The following figure shows the messages that can be sent from or to a SOR. Error messages
(ConfirmBODs) are always handled by the CSI (Common Services Infrastructure) application. Note that the
CSI can resend rejected messages to one of the applications; this is not displayed in the following picture.
Receiving BODs in LN
When a BOD from ION arrives at the ION LN Adapter instance for an LN company, the incoming BOD is handled
as a business object request. The verb instances for the BOD are unchanged, only the format of the ‘envelope’
(control data) is changed to match the business object runtime. The business object name and method are
derived from the BOD noun and verb. The request is then forwarded to the dispatcher. The dispatcher’s BDE
method interface can also be called directly for non-BOD BDEs. This is done by the OpenWorld Adapter for
LN..
The dispatcher finds the specified business object implementation and has it execute the method. The method
returns a response (if success) or a result (if error). If applicable, the response or result is translated to a reply
BOD (such as Acknowledge or Confirm), and is published to the reply destination as specified by the ION LN
Adapter.
The incoming BOD message is only removed from the incoming queue after completely processing the
incoming BOD. So it remains in the queue until the ION LN Adapter receives a reply that it can be deleted.
That is, until the business object method has been executed and the reply BOD (if any) has been published
successfully. So the flow from the ION LN Adapter to LN is synchronous.
When the process for a BOD message has ended, the ION LN Adapter can take the next message from ION, to
have it processed in the same way.
Publishing BODs from LN
Events are published from LN through the standard business object event publishing interface. When an event
is published for a business object that implements a BOD interface, then the message is formatted as a BOD.
Otherwise it is published as a BDE event.
BODs are published to ION.
If LN is in an event producer role, a subscription is needed for each business object that needs to publish. In
the BDE paradigm, the SubscribeEvent and UnsubscribeEvent methods are available for this. In the BOD
paradigm, ‘subscriptions’ are created automatically from outside LN.
Regarding error handling, any error that occurs in LN while trying to create or publish a message, is returned
to the application. (This is different compared to BDEs, where error messages are sent to the LN Adapter,
which will publish or log the error.)

## Modeling and Implementation

## Overview

Business Object
To implement the BODs for an OAGIS noun, a public BII is used. The BID will use the OAGIS noun as its name.
The public implementation for this BII in LN will have a name that is equal to the noun with a postfix ‘BOD’.
A protected implementation for a BID of type BOD can have ‘any’ name.
The postfix is used to avoid clashes with existing business objects (such as ‘PurchaseOrder’). For BIDs of type
BOD, the corresponding business object in LN will always use the BII name as its name, also for public BIIs.
Additionally, the LN Implementation Generator will report an error if the BID is of type BOD and the BII is
public, but the BII name is unequal to the BID name with a postfix ‘BOD’.
Hint
It is advised to use multiple BIDs and BIIs to implement a BOD noun. In the first place, a BOD noun usually is
a complex structure, combining multiple associated objects. For example, an order contains customer or
supplier data, address data, item data, etc. Creating multiple business objects for this helps to implement
the BOD in a structured way. In the second place, not only associated objects need to be separate business
objects, but also the main object can be a separate BDE type of business object. This enables reuse of the
BOD noun for BDE-based integrations. And it makes testing easier, because you can test underlying methods
such as Show or Create, which otherwise cannot be tested from the LN Studio Test Tool, because in the BOD
they will not be a part of the public interface.
An example is shown in the following picture:
Events
For BOD BIDs, events must be modeled in the LN Studio user interface. The developer specifies which messages
can be sent or received for a BID. No public methods are modeled.
In the BII model, events are not modeled explicitly. A fixed, predefined relation exists between the events in
the BID and the methods in the BII. No ‘event implementation’ entity is introduced in the BII. Consequently,
the mapping of events to method implementations is implicit. The LN Studio user interface will report a
problem if the method implementations in the BII do not match the modeled events from the BID.
Both sending and receiving events is done through method implementations.
The required implementations are as follows:
Implementation for
‘Can Be Received’
Implementation for ‘Can Be Published’
Event in BID
OnProcess
PublishEvent and ShowAndPublishProcessBOD
Process
OnAcknowledge
n/a (handled through OnProcess)
Acknowledge
OnSync
PublishEvent and ShowAndPublishSyncBOD
Sync
OnLoad
PublishEvent and ShowAndPublishLoadBOD
Load
OnPost
PublishEvent and ShowAndPublishPostBOD
Post
OnUpdate
PublishEvent and ShowAndPublishUpdateBOD
Update
unsupported
unsupported
Get
unsupported
unsupported
Show
n/a (LN cannot receive Confirm
BODs)
n/a (Confirm BODs are sent through the On methods)
Confirm
Overview of Methods
A number of predefined verbs are used for BODs: Sync, Load, Post, Update, Process, and Acknowledge.
Depending on the situation, the business object will have to be able to receive such BODs, or send them, or
both.
For receiving BODs, a method On<Verb> must be implemented, for example, OnSync, OnProcess,
OnAcknowledge. The ‘On’ is added to make clear that the methods are for receiving BODs, not for sending
BODs, to avoid a name clash for the existing standard Show method and to avoid confusion with existing
specific methods. For sending BODs, the event publishing methods are used.
The business object offers the following methods (or a subset):
•
Methods for receiving requests: OnSync, OnLoad, OnPost, OnUpdate, OnProcess,
•
Methods for receiving replies on sent requests: OnAcknowledge (used after sending a Process request).
•
Method for sending events or request BODs: PublishEvent. This method must be implemented if a Process,
Sync, Load, Post or Update event can be published. The ShowAndPublish<Verb>BOD methods (see
following section Publishing BODs from the LN Application) are not modeled explicitly, but will
automatically available if the PublishEvent is available.
•
For using the ShowAndPublish<Verb>BOD methods, also the Show method must be available.
Each of these methods will be protected. The SubscribeEvent and UnsubscribeEvent methods (as used for
BDE event publishing) are not used for BODs.
The business object implementation can make use of (protected) standard methods such as Create, Change
and Delete. These can be helpful to easily implement the OnSync, OnLoad, etc. These methods can either be
included in the same implementation as protected methods, or they can be implemented in a separate
business object.

### Methods for Incoming BODs

Incoming ‘Request’ BODs
The following business object methods are needed for receiving request-type BODs in LN.
Reply BODs
Required Method
Incoming BOD
Acknowledge or Confirm or none
OnProcess
Process
Confirm or none
OnSync
Sync
Confirm or none
OnLoad
Load
Confirm or none
OnPost
Post
Confirm or none
OnUpdate
Update
For the OnProcess method the developer must make sure that:
•
The method returns a response (so not a result) if an Acknowledge BOD must be sent.
•
In the response, a controlling attribute ‘actionCode’ is available to indicate the
ActionExpression.actionCode for the acknowledge BOD.
•
The method returns a result if and only if a Confirm BOD must be sent.
The actionCode must be set in a method hook for the OnProcess method using:
ret.bool = setControlAttribute(“actionCode”, actionCodeValue)
Or, in case of a batch implementation for the OnProcess method:
ret.bool = setControlAttributeInResponse(o.response, “actionCode”,
actionCodeValue)
If these functions are invoked multiple times, only the last value is used. If it is unused, no acknowledge BOD
will be sent.
The setControlAttribute or setControlAttributeInResponse can be used to include any control element (except
complex XML structures).
Regarding the actionCode, note the following:
•
The actionCode for an Acknowledge BOD will be: ‘Accepted’, ‘Modified’ or ‘Rejected’. The value is used
for the BOD as a whole, so it cannot be set per object instance. So the response cannot indicate that on
order instance is ‘Modified’ and another one is ‘Accepted’. In that case the actionCode will simply be
‘Modified’.
•
If the actionCode is empty, then no Acknowledge BOD is sent. This is achieved by using
setControlAttribute("actionCode", "") Reason: if a business object method has output arguments, then
the standard business object runtime will always create a response. This means that it will be impossible
for the application to send an Acknowledge in some cases, while not sending an Acknowledge (and not
sending a Confirm either) in other cases. Therefore the application is allowed to use an empty actionCode
to suppress the Acknowledge message, if needed.
•
In case of ‘Accepted’ or ‘Rejected’, the noun portion can be empty. However, this is unsupported in the
standard business object runtime. If the noun must be empty, then the OnProcess implementation must
make sure no data is included in the response. However, in practice data will be needed, because the
receiving party must at least be able to identify the involved noun instance. The reason for that is that
at this moment we are unable to link the received Acknowledge to a sent Process otherwise.Anyhow, the
LN implementation can set the actionCode to ‘Modified’ if needed, for example if the value for one or
more attributes is generated within LN, or if it is desirable to send an Acknowledge anyhow.
•
Additionally, in case of ‘Modified’ the noun must only include changed elements. However, this is not
done automatically by the standard logic. By default, all output attributes are included. So if needed it
must be programmed in the on execute hook for the OnProcess method (or an underlying protected
method).
•
Regarding the distinction between an Acknowledge having actionCode ‘Rejected’ and a Confirm BOD: if
a Process request resulted in a state change in LN, use Acknowledge, otherwise use Confirm. When
receiving an Acknowledge having status 'rejected' on the requesting side, a user can ask 'Why has purchase
order 1234 been rejected?' And the LN user can check the system, find the purchase order and explain
the situation. In case of a Confirm, the database transaction was aborted. The instance is not stored at
the system of record. Note that this matches the distinction between ‘response’ and ‘result’ in BDE terms:
in case of a result, the transaction is aborted.
For other methods the developer must make sure that:
•
The method never returns any output in the response (except warnings in the information area).
•
The method contains one or more messages in the response information area if warnings must be logged,
but no Confirm BOD must be sent.
•
The method returns a result if and only if a confirm BOD must be sent.
•
In the ‘On’ methods, the ActionExpression.actionCode from the incoming BOD can be retrieved in any
BII hook using:
ret.bool = getControlAttribute(“actionCode”, actionCodeValue)
To summarize, the following picture shows the flow for two typical ‘from bus’ scenarios: the
Process/Acknowledge cycle and the Sync handling.
Incoming ‘Reply’ BODs
If LN published a Process BOD, then it may asynchronously receive a BOD in reply. The following table lists
the method that is needed for receiving replies on requests that were sent from LN.
Reply BODs
Required Method
Incoming BOD
none
OnAcknowledge
Acknowledge
For this method the developer must make sure that:
•
The method never returns any output in the response (except warnings in the information area).
•
The method contains one or more messages in the response information area if warnings must be logged.
•
The method returns a result if and only if a confirm BOD must be sent.
Note:  Confirm BODs will not (or at least: must not) arrive at LN. Consequently, no OnConfirm method is
needed. An OnAcknowledge method is only needed if LN publishes ‘process’ events for that business object.
Again, the getControlAttribute() function can be used to retrieve the ActionExpression.actionCode, see
Incoming ‘Request’ BODs, above.
An Acknowledge that is received is related to a Process request that was sent before. The OnAcknowledge
method must be able to determine that relation.
In some cases the (identifying) attributes will be sufficient for the application to handle the incoming
Acknowledge. But this will not always be the case, because the application that received the Process and
sent the Acknowledge may have generated a new identifier or returned an already existing object. In that
case the LN application can determine the relation between Process message and Acknowledge message as
follows.
When sending a BOD using ShowAndPublishProcessBOD, you can specify a three-part ID (see following section
“Details”). In the OnAcknowledge, if you create a batch implementation you can use one or more of the
following lines in the on execute hook:
ret.bool = getControlAttributeFromRequest(i.request,
"originalDocumentID", original.document.id)
ret.bool = getControlAttributeFromRequest(i.request,
"originalRevisionID", original.revision.id)
ret.bool = getControlAttributeFromRequest(i.request,
"originalVariationID", original.variation.id)
This will retrieve the information from the OriginalApplicationArea of the Acknowledge BOD. So the resulting
IDs must match the IDs as set in the ShowAndPublishProcessBOD method.
In case of a top-down implementation, you can use the getControlAttribute function instead of
getControlAttributeFromRequest.

### Methods for Outgoing BODs

The following table lists the methods that are needed for sending BODs from LN.
Required Methods
Outgoing BOD
PublishEvent, Show; when sending Process or Get BODs, the OnAcknowl-
edge is also needed for handling the incoming reply BOD (see sec-
tion Methods for Incoming BODs).
Request BODs (Process, Sync,
Load, Post, Update)
none
Reply BODs (Acknowledge,
Confirm)
To be able to send request BODs, the business interface (BI) must offer the PublishEvent method. In the model
and its implementation, the developer must make sure that the method complies with the Business Data
Entity Implementation Standard and Event Management Standard.
The Show method is needed to enable the LN application to publish BODs using ShowAndPublish<Verb>BOD
methods.
For BODs, publishing is done from the LN application, so the application must be adapted to be able to publish
the required events. See Publishing BODs from the LN Application on page 140.
The PublishEvent method can be used to publish the following events (or a subset): Process, Sync, Load, Post,
and Update. It is not needed to publish Confirm or Acknowledge events through the business object, because
those BODs are created automatically while processing an incoming request BOD.
The table provides an overview for the events that can be sent and how this is done:
Outgoing BOD (Verb)
Event Action(s)
Publishing Method
Process
Process
PublishEvent
Sync
Sync
Load
Load
Post
Post
Update
Update
Process
n/a
ShowAndPublishProcessBOD
Sync
n/a
ShowAndPublishSyncBOD
Load
n/a
ShowAndPublishLoadBOD
Post
n/a
ShowAndPublishPostBOD
Update
n/a
ShowAndPublishUpdateBOD
When using PublishEvent, both the verb (eventAction) and actionCode are explicitly specified by the sending
LN application.
When using ShowAndPublish<Verb>BOD, a separate publishing function exists for each verb.
Note:  In case of BDE change events, each business object and component instance will have an actionType
attribute to indicate the action at that level. The actionType will be ‘create’, ‘change’, ‘delete’ or ‘unchanged’.
These action types are not allowed for BODs according to the OAGIS XSDs, so they are not included. This
implies however that part of the semantics will be lost.
For the BOD, the interpretation might be:
•
If only identifiers are included for a business object or component then the action type is ‘delete’.
•
Otherwise the action type is undefined (it may be create, change or unchanged). When using a protected
Change method to process the BOD, the createOrChange action type may be useful (see Action Types
on page 32).
To summarize, the following picture shows the flow for a typical ‘to bus’ scenario.
LN sends a Process BOD and after some time (asynchronously) can receive an Acknowledge BOD. Although
technically two things happen at the application server (sending a BOD and receiving a BOD), functionally
this is a single scenario.

### Method Arguments

The following table lists the input and output attributes that are relevant for BOD methods.
Output only
Input only
Input/Output
Method
Public attributes for
which the value is al-
ways determined inside
LN
none
All public attributes ex-
cept those listed for
‘output only’
OnProcess
none
All public attributes ex-
cept attributes for
which the value is al-
ways determined inside
LN
none
OnSync
none
same as OnSync
none
OnLoad
none
same as OnSync
none
OnPost
none
same as OnSync
none
OnUpdate
none
same as OnSync
none
OnAcknowledge
none
All public attributes
none
PublishEvent (protected)
All public attributes
none
none
List (protected)
Output only
Input only
Input/Output
Method
All public attributes
none
Identifiers for top-level
component
Show (protected)
Public attributes for
which the value is al-
ways determined inside
LN
none
All public attributes ex-
cept those listed for
‘output only’
Create (protected)
Public attributes for
which the value is al-
ways determined inside
LN
none
All public attributes ex-
cept those listed for
‘output only’
Change (protected)
none
Identifiers for top-level
component
none
Delete (protected)
The method arguments for the ‘On’ methods do not have to be modeled explicitly in the LN Studio. They are
handled automatically.

### Helper functions

As mentioned earlier in this chapter, a number of helper functions are available which can be used in hooks.
These functions are discussed in Assisting Functions on page 73.

### Examples

Sending a BOD
Methods PublishEvent and Show are available as protected methods. No specific implementation is needed.
For code that is required for publishing any event from the LN application, refer to Publishing BODs from the
LN Application on page 140.
Receiving a BOD
To be able to receive a Sync BOD, a public OnSync method is modeled. This method is implemented on the
top-level component, using processing scope ‘batch’. Additionally protected methods Create, Change and
Delete are available.
Assuming the implementation identifier is ppmmm123, the on execute hook for the OnSync method contains
the following code:
| Important: this is a hypothetical example for an OnSync hook,
| for educational purposes only.
| If is not necessarily a realistic, optimal or advised implementation.
table tppmmm123 | orders
domain ppmmm.docu document.id | first identifying attribute
domain ppmmm.revi revision.id | second identifying attribute
domain ppmmm.docu dum.doc.id | dummy variable to avoid change of record buffer
string action.code(20) | action to be done, either “add”, “change” or “delete”
or
| empty/missing
long ret.method  | return value from business object method
long ret.exec   | return value from exec_dll_function
#define EXEC_METHOD_AND_RETURN(method_name)
^  | we must dynamically invoke methods to avoid a dependency loop
^  | between public and protected library.
^  ret.exec = exec_dll_function(“oppmmmbl123sb00”,
^     “ppmmm.bl123sb00.##method_name##”,
^     ret.method, i.request, o.response, o.result)
^  if retl.exec <> 0 then
^   dal.set.error.message(“ppmmm.0003”, “##method_name##”)
^   |* Unable to handle incoming Sync message because method %s is
^   |* missing in OrderBOD
^   return(DALHOOKERROR)
^  else
^   return(ret.method) | either 0 (OK) or DALHOOKERROR
^  endif
if not getControlAttribute(“actionCode”, action.code) then
| no problem, action.code is empty
endif
if strip$(tolower$(action.code)) = “delete” then
| invoke Delete method
EXEC_METHOD_AND_RETURN(Delete)
else
| action code is ‘Add’, ‘Change’ or undefined;
| determine required action based on existence of object instance
| get identifying values
if not getAttributeValueFromRequest(i.request,
“OrderBOD. Header.ID.DocumentID”, document.id)
then
dal.set.error.message(“ppmmm.0001”)
|* Incoming Sync message does not contain DocumentID
return(DALHOOKERROR)
endif
if not getAttributeValueFromRequest(i.request,
“OrderBOD. Header.ID.RevisionID”, revision.id)
then
| no problem; assuming revision id can be empty
endif
| check existence of order
select ppmmm123.docu:dum.doc.id
from ppmmm123
where ppmmm123.docu = :document.id and ppmmm123.revi = :revision.id
as set with 1 rows
selectdo
| order already exists; invoke Change method
EXEC_METHOD_AND_RETURN(Change)
selectempty
| order does not exist; invoke Create method
EXEC_METHOD_AND_RETURN(Create)
endselect
| we must not get here…
dal.set.error.message(“ppmmm.0002”, document.id, revision.id)
|* Error reading order ‘%s-%s’ from the database
return(DALHOOKERROR)
endif
A simplified example for the on execute hook of an OnProcess method (again a ‘batch’ implementation), to
illustrate the setting of the actionCode, which makes sure that an Acknowledge BOD is sent in reply:
| Important: this is a hypothetical example for an OnProcess hook,
| for educational purposes only.
| If is not necessarily a realistic, optimal or advised implementation.
long ret.method  | return value from business object method
long ret.exec   | return value from exec_dll_function
| we will dynamically invoke the Create method to avoid a dependency loop
| between public and protected library.
ret.exec = exec_dll_function(“oppmmmbl123sb00”, “ppmmm.bl123sb00.Create”,
ret.method, i.request, o.response, o.result)
if retl.exec <> 0 then
dal.set.error.message(“ppmmm.0004”)
|* Unable to handle incoming Process message because Create method is missing
|* in OrderBOD
return(DALHOOKERROR)
else
if ret.method <> 0 then
dal.set.error.message(“ppmmm.0005”)
|* Unable to handle incoming Process message because Create method in
|* OrderBOD returned an error
return(DALHOOKERROR)
else
if not setControlAttributeInResponse(o.response, "actionCode", "Modified") then
dal.set.error.message(“ppmmm.0006”)
|* Cannot set actionCode; unable to send Acknowledge reply for incoming
|* Process message
return(DALHOOKERROR)
else
return(0) | OK
endif
endif
endif

## Publishing BODs from the LN Application

## Overview

Publishing Methods
This section describes how to adapt the LN application to publish BODs. A number of predefined methods is
available to publish from LN.
No interface is available publishing for reply BODs (Confirm, Acknowledge), because those are handled
automatically. For request BODs, the following event publishing methods can be used:
•
PublishEvent;
•
ShowAndPublishSyncBOD, ShowAndPublishProcessBOD, ShowAndPublishLoadBOD,
ShowAndPublishPostBOD, ShowAndPublishUpdateBOD. In the remainder of this document, these
methods can be referred to as ShowAndPublish<Verb>BOD.
For BOD-type business objects, the ShowAndPublish<Verb>BOD methods must be used instead of
ShowAndPublishEvent or ShowAndPublishStandardEvent.
Which Verb to Use
Section Methods for Outgoing BODs on page 134 lists the events that can be published for BOD-type business
objects.
The LN application must not publish Confirm, Acknowledge, or Show BODs.
Regarding the difference between Sync on the one hand and Load, Post, and Update on the other:
•
LN must send a Sync for business object instances for which it is the ‘system of record’. In other words,
each instance that was created inside the LN instance.
•
LN must send a Process, Load, Post or Update if an instance needs to be created outside the current LN
instance, or if an instance that is owned outside the current LN instance needs to be changed.
When implementing LN and other applications at a customer site, ownership may differ per business object
(class), but also for object instances of the same class. For example: items are always created in company
100 and sales orders are created 200 or 300 where each company uses another range of order numbers.

### Details

ShowAndPublishEvent
For business objects of type ‘BOD’, the ShowAndPublishEvent must not be used. Use the
ShowAndPublish<Verb>BOD methods instead.
ShowAndPublish Verb BOD
For business objects of type ‘BOD’ having the PublishEvent method implemented, the following methods are
also available:
ShowAndPublishSyncBOD, ShowAndPublishProcessBOD, ShowAndPublishLoadBOD, ShowAndPublishPostBOD,
ShowAndPublishUpdateBOD.
However, these functions will only be available for the events that are marked as ‘can be published’ in the
BID.
The interface is as follows:
long ppmmm.bl999st00.OrderBOD.ShowAndPublish<Verb>BOD(
domain    ppmmm.orno  i.internalOrderNumber,  | for example
const     string      i.actionCode,
const     string      i.documentId,
const     string      i.revisionId,
const     string      i.variationId,
const     string      i.tenantId,
const     string      i.accountingEntityId,
const     string      i.locationId)
The behavior of the ShowAndPublish<Verb>BOD method is comparable to the ShowAndPublishEvent (see
ShowAndPublishEvent on page 97), except that additional details as needed for BODs can be set, the error
handling differs, and the ShowAndPublish<Verb>BOD methods are unavailable for subcomponents.
The methods must be called from within a database transaction.
The objects are published as they are at the moment of publishing. So if an object is changed and that event
must be published, the publishing method must be invoked after the actual change (but before the commit
of the transaction). For example, the after.save hook of a DAL or the after.after.save hook of a user exit script
can be used.
Input:
•
The parameter shown above as i.internalOrderNumber will be different per business object and per
component. Also the number of parameters will differ. See the specifications for ShowAndPublishEvent
in ShowAndPublishEvent on page 97.
•
i.actionCode. When publishing a Process, Sync, Load, Post or Update request, the developer can set an
‘actionCode’ controlling attribute. The actionCode is used to set the actionCode XML attribute of
ActionCriteria.ActionExpression in the verb part of the BOD. The actionCode values that can be used are
“Add”, “Replace”, “Change”, “Delete”, or an empty string. If empty, no actionCode attribute will be
included in the BOD, and also its empty parent nodes ActionExpression and ActionCriteria will be omitted.
If i.actionCode is “Delete”, the Show method is not invoked for the object instance. In that case only the
identifiers of the top-level component are included in the message to be sent. This is comparable to the
ShowAndPublishStandardEvent for event action ‘delete’, see ShowAndPublishStandardEvent on page
100.
Refer to BOD Message Contents on page 146on how the action code is included in the BOD application
area.
•
i.documentId. Part of the BODID (see specifications below). This element must be filled.
•
i.revisionId. Part of the BODID (see specifications below).
•
i.variationId. Part of the BODID (see specifications below).
•
i.tenantId. Part of the BODID (see specifications below). This element must be filled.
•
i.accountingEntityId. Part of the BODID (see specifications below).
•
i.locationId. Part of the BODID (see specifications below).
The BOD that is published will contain a BODID (refer to BOD Message Contents on page 146 on the location
of the BODID in the BOD application area). The BODID will have the following format:
infor-nid:<tenantId>:<accountingEntityId>:<locationId>:<documentId>:<revision
Id>?<Noun>&verb=<Verb>&variationID=<variationId>
For example, if:
•
ShowAndPublishSyncBOD is used for the SalesOrderBOD
•
i.documentId = “ 12345”
•
i.revisionId = “”
•
i.variationId = “24 ”
•
i.tenantId =- “default”
•
i.accountingEntityId = “entity”
•
i.locationId = “ ”
then the BODID will be:
infor-nid:default:entity: :
12345:?SalesOrder&verb=Sync&variationID=24
The variationID name-value pair will only be available if i.variationId is filled (not isspace).
Note that leading and trailing spaces are not removed.
Each of the IDs must be of the normalizedString type (see http://www.w3.org/TR/xmlschema-2/
#normalizedString). A normalizedString must not contain carriage return (#xD), line feed (#xA) or tab (#x9)
characters. The contents of the IDs are not checked inside the ShowAndPublish<Verb>BOD, except for an
'isspace' check on mandatory IDs.
It is advised to avoid colons (‘:’) in document id, revision id variation id, tenant id, accounting entity id, and
location id. If you include colons, the application receiving the event may have problems interpreting the
BODID.
Output:
•
Return value: 0 if successful, <> 0 if an error occurred. All errors that occur until the message is stored
safely in the outgoing queue (actually a table) are reported back to the calling application.
•
If the return value <> 0 then one or more DAL error messages are set. If return value = 0 then one or more
DAL warning messages may be set. The DAL messages will at least include the business object name or
noun and verb. The messages do not have to include all details. Detailed information may be logged in
$BSE/log. In that case the message will contain a reference to the details consisting of log file name
(including path) and a timestamp that is included in the log file
The component ID cannot be specified in ShowAndPublish<Verb>BOD. The component ID will always contain
“erp”.
When specifying incorrect input the following happens:
Return value <> 0. Note: action codes “Accepted”, “Modified” or
“Rejected” cannot be used in ShowAndPublish<Verb>BOD.
i.actionCode not in { “Add”, “Re-
place”, “Change”, “Delete”, empty
string }
Return value <> 0.
i.documentId is empty or contains
spaces only
This is not detected; the technology cannot validate whether the
application specifies the correct values. Also no check is done on
whether these parameters contain valid characters only. If one or
more incorrect values are specified then ION or the receiving appli-
cation may run into an error.
Incorrect i.documentId, i.revisionId,
i.variationId, i.tenandId, i.accountin-
gEntityId, or i.locationId
Other exceptions are handled in the same way as in ShowAndPublishEvent, see ShowAndPublishEvent on
page 97.
Note:
•
The exception handling differs significantly from ShowAndPublishEvent as used for BDE events.
•
The exceptions that result in a return value <> 0 may also do so if no ‘subscription’ exists for the
corresponding noun and verb.
The following example shows how a ShowAndPublishSyncBOD method can be used to publish events occurring
in LN. The last column shows how the receiving application can act when receiving the event.
Event Processing in OnSync
Event Publishing
Event occurring in LN
Use the standard Create method
ShowAndPublishSyncBOD on
header, action code ‘Add’
Create an order
Use the standard Change method
ShowAndPublishSyncBOD on
header, action code ‘Change’
Change an order header
Use the standard Delete method
ShowAndPublishSyncBOD on
header, action code ‘Delete’
Delete an order
Use the standard Change method
after setting action type ‘createOr-
Change’ for all components
ShowAndPublishSyncBOD on
header, action code ‘Delete
Create an order line
Delta detection (see below)
ShowAndPublishSyncBOD on
header, action code ‘Replace’
same as Create an order line
same as Create an order line
Change an order line
Event Processing in OnSync
Event Publishing
Event occurring in LN
Delta detection (see below)
ShowAndPublishSyncBOD on
header, action code ‘Replace’
Delete an order line
Note:  Unfortunately, in a BOD you cannot set action types at component level. Only an action code at message
level is available. Because of this a rather complex delta detection process is needed. The main problem is
that for a ‘Replace’, deleted subcomponent instances (such as order lines) are not listed explicitly in the BOD.
So the receiving application must compare the incoming BOD to its own persistent data. Additionally, quite
some overhead exists for unchanged component instances, because either the receiving application must
check whether anything has changed, or the receiving application must simply change the existing data in
the database.
For example:
Required actions to synchronize
Incoming Sync BOD having ac-
tion code ‘Replace’
Database status when receiv-
ing the BOD
Change Order X, Delete Order line 1,
Change Order line 2, Create Order
line 3
Order X, Order line 2, Order line 3
Order X, Order line 1, Order line
2
Alternatively, you can simply delete the existing order and create the new one based on the incoming BOD.
However, in many cases that won’t work in practice, because deletion cannot be done if references to the
order exist.
PublishEvent
The interface for PublishEvent is specified in PublishEvent on page 96. Technically, the PublishEvent interface
is the same for publishing BODs.
However, when publishing an event for a BOD-type business object:
•
The PublishEvent method will return errors or warnings to the application instead of publishing/logging
them. This is done in the result output parameter for errors, and in the information area of the response
output parameter for warnings.
•
The eventAction must be a supported BOD verb.
•
You can include BOD-specific controlling data.
The following BOD-specific controlling elements can be used:
•
actionCode: see i.actionCode in ShowAndPublish<Verb>BOD. Note: if i.actionCode is “Replace”, the
complete object (including all subcomponent instances) must be included in the data area.
•
documentID: see i.documentId in ShowAndPublish<Verb>BOD..
•
revisionID: see i.revisionId in ShowAndPublish<Verb>BOD..
•
variationID: see i.variationId in ShowAndPublish<Verb>BOD..
•
tenantID: see i.tenantId in ShowAndPublish<Verb>BOD..
•
accountingEntityID: see i.accountingEntityId in ShowAndPublish<Verb>BOD..
•
locationID: see i.locationId in ShowAndPublish<Verb>BOD..
For example:
<PublishEventRequest>
<ControlArea>
<eventAction>Process</eventAction>
<actionCode>Add</actionCode>
<documentID>12345</documentID>
<revisionID/>
<variationID>2</variationID>
<tenantID>default</tenantID>
</ControlArea>
<DataArea>
<PurchaseOrderBOD>
…
</PurchaseOrderBOD>
</DataArea>
</PublishEventRequest>
The elements in the control area are handled as follows:
•
The tags are handled case-insensitively.
•
A warning is returned in the response if an unknown tag exists in the control area. A warning may not be
returned if no subscription exists. Known tags are the following standard event tags (eventAction,
eventPriority, eventTimestamp, eventTimestampSequenceNr, eventConsumer, eventHasMoreBatches,
EventReference, and destination) and the BOD-specific tags (such as actionCode, organizationalPath,
documentID, revisionID, and variationID), and the BOD-specific tags (such as actionCode, documentID,
revisionID, and variationID).
When specifying incorrect input the following happens:
•
Any of the elements occurs two or more times: this is not reported; one of the values will simply be used;
probably the last one.
•
No or an empty value for tenantID or documentID: an error is reported.
•
Empty value for any of the other elements: use the empty value.
•
Incorrect actionCode: this is not verified. The message is simply published using that actionCode; if it is
really a problem then ION or the receiving application will report an error.
•
Incorrect value or illegal characters used in documentID, revisionID, variationID, tenantID,
accountingEntityID, or locationID: this is not verified. The message is simply published; if it is really a
problem then ION or the receiving application will report an error.
‘Subscription’ Checking
When invoking one of the ShowAndPublish methods or PublishEvent, one of the first things that is done is a
check on whether the BOD (or BDE event) must be published (a 'subscription' exists).
However, in some cases extra application logic is executed for publishing, even before invoking the publishing
method. In that case this logic can be avoided by first checking whether publishing is on.
For that reason The following protected methods is available for BOD business objects:
boolean ppmmm.bl999st00.<BusinessObjectName>.EventMustBePublished (
const     string   i.verb)

### BOD Message Contents

## Overview

A BOD consists of three parts: application area, verb, and noun. The application area and verb part are built
in the Enterprise Server technology, which uses information from the BID/BII and from the
ShowAndPublish<Verb>BOD parameters (or PublishEvent input) to do this. The noun part (except for the
'BOD' noun) is defined in the BID in LN Studio and the BII makes sure the correct implementation for each of
the noun elements is available. Adapter logic in ION may fine-tune the contents of the BOD (including the
noun area).
The following XML illustrates the structure and contents of BODs published from LN. Tags and data that will
vary are shown in italics.
<VerbNoun
xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
xsi:schemaLocation="http://schema.infor.com/InforOAGIS/2
http://schema.infor.com/InforOAGIS/2/BODs/Developer/VerbNoun.xsd"
xmlns="http://schema.infor.com/InforOAGIS/2"
xmlns:xsd="http://www.w3.org/2001/XMLSchema"
releaseID="2">
<ApplicationArea>
<Sender>
<LogicalID>lid://some.logical.id</LogicalID>
<ComponentID>erp</ComponentID>
<ConfirmationCode>OnError</ConfirmationCode>
</Sender>
<CreationDateTime>2008-06-12T21:45:50Z</CreationDateTime>
<BODID>infor-nid:tenant:accEntity:locID:docID:revID?Noun&verb=Verb&
variationID=varID</BODID>
</ApplicationArea>
<DataArea>
<Verb>
<TenantID>tenant</TenantID>
<AccountingEntityID>accEntity</AccountingEntityID>
<LocationID>locID</LocationID>
<ActionCriteria>
<ActionExpression actionCode="actionCode"/>
</ActionCriteria>
</Verb>
<Noun>
…
</Noun>
</VerbNoun>
Application Area Contents
The following elements are included in the application area:
•
Sender.LogicalID, to identify the sending application. The logical ID of the application instance is prefixed
by ‘lid://’.
For example: ‘lid://infor.erpenterprise.europe.001’.
•
Sender.ComponentID, to identify a subcomponent within the sending application, if needed. For LN this
will always be ‘erp’.
•
BODID, to identify the BOD message. The BODID will differ slightly for reply BODs. Additionally, the
variationID name-value pair may be omitted. For details, see below.
•
ConfirmationCode. This will be ‘OnError’.
•
DateTime. This is a timestamp near the end of the application database transaction that published the
BOD.
The Sender.ReferenceID and other application area elements are unused.
For a request BOD the BODID will have the following format:
infor-nid:<tenantId>:<accountingEntityId>:<locationId>:<documentId>:<revisionId>
?<Noun>&verb=<Verb>&variationID=<variationID>
The variation ID name-value pair will only be included if it is specified. In other words, if not
isspace(i.variationId). The sequence of the name-value pairs is undefined.
For example, if ShowAndPublishSyncBOD is used for the SalesOrderBOD business object, where
•
i.documentId = " 12345 "
•
i.revisionId = ""
•
i.variationId = "24"
•
i.tenantId = "default"
•
i.accountingEntityId = "entity"
•
i.locationId = " "
then the BODID will be:
infor-nid:default:entity: : 12345
:?SalesOrder&verb=Sync&variationID=24
For a response BOD (Confirm, Acknowledge, and in the future also Show), the BODID is derived from the
BODID from the corresponding request BOD. Only the verb will be changed and a sequence name-value pair
will be added.
For example, if a BOD, having the following BODID, arrives:
infor-nid:default:entity:1:9876:1?SalesOrder&verb=Process&variationID=24
then the BODID for the response BOD will be:
infor-nid:default:entity:1:9876:1?SalesOrder&verb=Acknowledge&variationID=24&
sequence=1
or, if an error occurred:
infor-nid:default:entity:1:9876:1?SalesOrder&verb=Confirm&variationID=24&sequence=1
Verb Area
The verb area includes the tenant, accounting entity and location IDs, and the actionCode.
For reply BODs, ActionCriteria will be ResponseCriteria, and ActionExpression will be ResponseExpression.
Additionally, the verb area for a reply BOD includes the OriginalApplicationArea from the corresponding
request BOD.
Noun Area
The noun content is determined by the business interface as modeled in the LN Studio. The application code
and BII must make sure that the IDs as included in the noun part match the IDs as specified in the
ShowAndPublish<Verb>BOD method.

## ID Sequence for Incoming BODs

An incoming BOD can contain multiple IDs: a universal ID and IDs used by individual applications. Before a
BOD is offered to the business interface implementation in LN, the technology layer ensures that the relevant
ID for the receiving LN fortress is listed first. The business interface implementation only has to check the first
ID. This action is done for all sets of IDs included in the BOD.
More specifically, if multiple elements having name 'ID' are listed sequentially (without other nodes in
between), then the ID having an attribute schemeAgencyID equal to i.logical.id will be moved if necessary, it
is the first one in the sequence.
(Aside: actually the noun part of a BOD is responsibility of the business interface implementation / application.
This method is an exception to the rule, to reduce the development efforts needed to create a business
interface implementation in the LN Studio.)
For example, if the logical ID for the receiving LN application instance is "infor.ln.2" and incoming BOD contains:
...
<PartyID>
<AnotherElement1>value</AnotherElement1>
<ID accountingEntity="ae" location="loc" variationID="2">X123</ID>
<ID schemeName="System" schemeAgencyID="infor.ln.1">Y456</ID>
<ID schemeName="System" schemeAgencyID="infor.ln.2">Z456</ID>
<ID schemeName="System" schemeAgencyID="infor.sl.1">Q789</ID>
<AnotherElement2>value</AnotherElement2>
</PartyID>
...
then the BOD will be changed to:
...
<PartyID>
<AnotherElement1>value</AnotherElement1>
<ID schemeName="System" schemeAgencyID="infor.ln.2">Z456</ID>
<ID accountingEntity="ae" location="loc" variationID="2">X123</ID>
<ID schemeName="System" schemeAgencyID="infor.ln.1">Y456</ID>
<ID schemeName="System" schemeAgencyID="infor.sl.1">Q789</ID>
<AnotherElement2>value</AnotherElement2>
</PartyID>
...
If the BOD does not contain an ID having schemeAgencyID equal to the logical ID then the BOD will be
unchanged. For example, if the logical ID is "infor.ln.2" and incoming BOD contains:
...
<PartyID>
<ID schemeName="System" schemeAgencyID="infor.sl.1">Q789</ID>
<ID schemeName="System" schemeAgencyID="infor.ln.1">Z456</ID>
<ID accountingEntity="ae" location="loc" variationID="2">X123</ID>
</PartyID>
...
then the BOD will not be changed.

## Using Batch Settings in Outgoing BODs

For each business interface implementation of type 'bod' that is able to publish the Sync verb, it must be
possible to specify a batch id, batch sequence and batch size.
In that case the Sync BOD is published as usual, but additionally the following name-value pairs are added
to the BODID of the published BOD:
batchSequence=<i.batchSequence>&batchID=<i.batchID>&batchSize=<i.batchSize>
When using 'batch', batch id must be filled, batch sequence must always be filled. Batch size can be omitted;
it must be possible to publish a BOD without a batchSize name-value pair:
batchSequence=<i.batchSequence>&batchID=<i.batchID>.
Handling batch-elements for incoming BODs is out of scope

### Specifications

For all ShowAndPublish<Verb>BOD() methods, a new optional parameter is added:
long ppmmm.bl999st00.OrderBOD.ShowAndPublish<Verb>BOD(
domain ppmmm.orno i.internalOrderNumber,  | for example
const  string  i.actionCode,
const  string  i.documentId,
const  string  i.revisionId,
const  string  i.variationId,
const  string  i.tenantId,
const  string  i.accountingEntityId,
const  string  i.locationId,
[ long  i.settings ] )
Parameter i.settings optionally contains a 'struct' (XML) to specify the new optional settings and any future
additions.
These elements are currently handled:
•
batchID
•
batchSequence
•
batchSize
For example:
<Settings>
<batchSequence>...</batchSequence>
<batchID>...</batchID>
<batchSize>...</batchSize>
</Settings>
The behavior is as follows.
If batch elements are set, the BOD is published as usual, but additionally some name-value pairs are added
to the BODID of the published BOD:
•
If a batchSize element is included in the settings:
batchSequence=<batchSequence.data>&batchID=<batchID.data>&batchSize= <batchSize.data> For
example: infor-nid:acme:100:1:PO123:4?PurchaseOrder&verb=Sync&batchSequence=1&
batchID=infor.ln.1:1&batchSize=2
•
If no batchSize element is included in the settings:
batchSequence=<batchSequence.data>&batchID=<batchID.data> For example:
infor-nid:acme:100:1:PO123:4?PurchaseOrder&verb=Sync&batchSequence=2 &batchID=infor.ln.1:1
If a variationID is used, then the batch elements are added after variationID name-value pair.
For example:
infor-nid:acme:100:1:PO123:4?PurchaseOrder&verb=Sync&variationID=1& batchSequence=2&batchID=in
for.ln.1:1
Exception handling:
•
If batchSequence, batchID or batchSize does not exist or is empty then it is not included in the BODID.
Because empty values are ignored, you cannot set an empty value such as
batchSequence=2&batchID=&batchSize=2.
•
If batchSequence does not exist or is empty then batchID and batchSize are also ignored.
•
When including the same element multiple times, only one will be used.
•
For unknown elements a warning message is set. These elements are ignored, but the publishing continues,
to ensure compatibility for future releases. Note that element names are case-sensitive.
•
The contents of the elements is not checked; it can be checked in the application (e.g. tcboddll0001) if
needed.

## Publishing Get BODs and Receiving Show BODs in LN

To publish a Get BOD, LN invokes the PublishEvent for a BOD implementation. The PublishEvent request is
translated to a Get BOD and sent to the bus. At some point in time, a Show BOD is received in reply to the Get
BOD. The Show BOD is translated to a BDE request and the OnShow method is invoked

### Exception Handling

For LN the normal exception handling applies. If Process results in a ConfirmBOD, then an Acknowledge
('Rejected') is sent to notify the application that sent the Process. If a Get results in a ConfirmBOD, no similar
approach is used. The sending application is not notified when the Get results in a ConfirmBOD.
Example
PublishEvent
<PublishEventRequest>
<ControlArea>
<eventAction>Get</eventAction>
<documentID>SKU2307TNTCP1:1</documentID>
<revisionID></revisionID>
<variationID></variationID>
<tenantID>INFOR</tenantID>
<accountingEntityID>FP7-642</accountingEntityID>
<locationID>W_WMS1</locationID>
<maxItemsForGet>1</maxItemsForGet>
<ExpressionForGet>SKU2307TNTCP1</ExpressionForGet>
<expressionLanguageForGet>InforItemID</expressionLanguageForGet>
</ControlArea>
<DataArea>
<InventoryCountBOD/>
</DataArea>
</PublishEventRequest>
Note:
•
The actionCode cannot be used for Get.
•
The tags are handled case-insensitively.
Resulting Get BOD
(Note: the name spaces are subject to change)
<GetInventoryCount xmlns:ns1="http://schema.infor.com/InforOAGIS/2/unitcode/66411:2001"
xmlns<GetInventoryCount xmlns:ns1="http://schema.infor.com/InforOAGIS/2/unitcode/66411:2001"
xmlns:ns2="http://schema.infor.com/InforOAGIS/2/currencycode/54217:2001"
xmlns="http://schema.infor.com/InforOAGIS/2"
xmlns:ns4="http://schema.infor.com/InforOAGIS/2/languagecode/5639:1988"
xmlns:ns5="http://www.openapplications.org/oagis/9/codelists"
xmlns:ns6="http://www.openapplications.org/oagis/9/unqualifieddatatypes/1.1"
xmlns:ns7="http://www.openapplications.org/oagis/9/qualifieddatatypes/1.1"
xmlns:ns8="http://schema.infor.com/InforOAGIS/2/IANAMIMEMediaTypes:2003"
xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
xsi:schemaLocation="http://schema.infor.com/InforOAGIS/2 http://coredev.in
for.com/svn/BODs/branches/v2.3.x/InforOAGIS/BODs/Developer/GetInventoryCount.xsd"
releaseID="releaseID1" versionID="versionID1" systemEnvironmentCode="Production"
languageCode="en-US">
<ApplicationArea>
<Sender>
<LogicalID>lid://infor.ln.local</LogicalID>
<ComponentID>ERP LN</ComponentID>
</Sender>
<CreationDateTime>2010-06-22T12:36:37Z</CreationDateTime>
<BODID>infor-nid:INFOR:FP7-642:W_WMS1:SKU2307TNTCP1:1?InventoryCount&amp;verb=Get</BODID>
:ns2="http://schema.infor.com/InforOAGIS/2/currencycode/54217:2001"
xmlns="http://schema.infor.com/InforOAGIS/2"
xmlns:ns4="http://schema.infor.com/InforOAGIS/2/languagecode/5639:1988"
xmlns:ns5="http://www.openapplications.org/oagis/9/codelists"
xmlns:ns6="http://www.openapplications.org/oagis/9/unqualifieddatatypes/1.1"
xmlns:ns7="http://www.openapplications.org/oagis/9/qualifieddatatypes/1.1"
xmlns:ns8="http://schema.infor.com/InforOAGIS/2/IANAMIMEMediaTypes:2003"
xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
xsi:schemaLocation="http://schema.infor.com/InforOAGIS/2 http://coredev.in
for.com/svn/BODs/branches/v2.3.x/InforOAGIS/BODs/Developer/GetInventoryCount.xsd"
releaseID="releaseID1" versionID="versionID1" systemEnvironmentCode="Production"
languageCode="en-US">
<ApplicationArea>
<Sender>
<LogicalID>lid://infor.ln.local</LogicalID>
<ComponentID>ERP LN</ComponentID>
</Sender>
<CreationDateTime>2010-06-22T12:36:37Z</CreationDateTime>
<BODID>infor-nid:INFOR:FP7-642:W_WMS1:SKU2307TNTCP1:1?InventoryCount&amp;verb=Get</BODID>
</ApplicationArea>
<DataArea>
<Get maxItems="1">
<TenantID>INFOR</TenantID>
<AccountingEntityID>FP7-642</AccountingEntityID>
<LocationID>W_WMS1</LocationID>
<Expression expressionLanguage="InforItemID">SKU2307TNTCP1</Expression>
</Get>
<InventoryCount>
</InventoryCount>
</DataArea>
</GetInventoryCount>
Incoming Show BOD
<ShowInventoryCount xmlns="http://schema.infor.com/InforOAGIS/2" releaseID="2.3.2" version
ID="2.3.2">
<ApplicationArea>
<Sender>
<LogicalID>lid://infor.ln.local</LogicalID>
<ComponentID>ERP LN</ComponentID>
</Sender>
<CreationDateTime>2010-06-22T21:01:02Z</CreationDateTime>
<BODID>infor-nid:INFOR:FP7-642:W_WMS1:SKU2307TNTCP1_9:1?InventoryCount&amp;verb=Show</BO
DID>
</ApplicationArea>
<DataArea>
<Show recordSetCount="1" recordSetTotal="1" recordSetCompleteIndicator="true">
<TenantID>INFOR</TenantID>
<AccountingEntityID>FP7-642</AccountingEntityID>
<LocationID>W_WMS1</LocationID>
</Show>
<InventoryCount>
<InventoryCountHeader>
<DocumentID>
<ID accountingEntity="FP7-642" location="W_WMS1" variation
ID="1">SKU2307TNTCP1_9</ID>
</DocumentID>
<DocumentDateTime>2010-06-07T20:00:39Z</DocumentDateTime>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
<WarehouseLocation>
<ID accountingEntity="FP7-642">W_WMS1</ID>
</WarehouseLocation>
<TotalQuantity unitCode="EA">3050</TotalQuantity>
</InventoryCountHeader>
<InventoryCountLine>
<LineNumber>1</LineNumber>
<Item>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
</Item>
<Quantity unitCode="EA">1000.0</Quantity>
<StorageLocation>
<IDs>
<ID accountingEntity="FP7-642" sequence="1" sequenceName="Ware
house">W_WMS1</ID>
</IDs>
</StorageLocation>
<HoldCodes>
<Code listID="HoldCode">PIHOLD</Code>
</HoldCodes>
</InventoryCountLine>
<InventoryCountLine>
<LineNumber>2</LineNumber>
<Item>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
</Item>
<Quantity unitCode="EA">1022.0</Quantity>
<HoldCodes>
<Code listID="HoldCode">PIHOLD</Code>
</HoldCodes>
</InventoryCountLine>
</InventoryCount>
</DataArea>
</ShowInventoryCount>
Note: The following elements can be used and may become available in the control data:
•
- recordSetCount: This is the sequence number of this BOD when a series of BODs is used as a response
to a single Get.
•
- recordSetTotal: This optional element contains the anticipated number of BODs that will be sent in this
batch of Show messages. It may not be completely accurate, and should be treated as an estimate. This
can be used by a progress bar to show percent complete.
•
recordSetCompleteIndicator: This is used to indicate the last BOD in a sequence.
Corresponding Request for the OnShow Method
<OnShowRequest>
<ControlArea>
<BODApplicationArea>
<Sender>
<LogicalID>lid://infor.ln.local</LogicalID>
<ComponentID>ERP LN</ComponentID>
</Sender>
<CreationDateTime>2010-06-22T21:01:02Z</CreationDateTime>
<BODID>infor-nid:INFOR:FP7-642:W_WMS1:SKU2307TNTCP1_9:1?Invento
ryCount&amp;verb=Show</BODID>
</BODApplicationArea>
<BODDataArea>
<Show recordSetCompleteIndicator="true">
<TenantID>INFOR</TenantID>
<AccountingEntityID>FP7-642</AccountingEntityID>
<LocationID>W_WMS1</LocationID>
</Show>
</BODDataArea>
<processingScope>NA</processingScope>
</ControlArea>
<DataArea>
<InventoryCountBOD>
<InventoryCountHeader>
<DocumentID>
<ID accountingEntity="FP7-642" location="W_WMS1" variation
ID="1">SKU2307TNTCP1_9</ID>
</DocumentID>
<DocumentDateTime>2010-06-07T20:00:39Z</DocumentDateTime>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
<WarehouseLocation>
<ID accountingEntity="FP7-642">W_WMS1</ID>
</WarehouseLocation>
<TotalQuantity
unitCode="EA">3050</TotalQuantity>
</InventoryCountHeader>
<InventoryCountLine>
<LineNumber>1</LineNumber>
<Item>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
</Item>
<Quantity unitCode="EA">1000.0</Quantity>
<StorageLocation>
<IDs>
<ID accountingEntity="FP7-642" sequence="1" sequenceName="Ware
house">W_WMS1</ID>
</IDs>
</StorageLocation>
<HoldCodes>
<Code listID="HoldCode">PIHOLD</Code>
</HoldCodes>
</InventoryCountLine>
<InventoryCountLine>
<LineNumber>2</LineNumber>
<Item>
<ItemID>
<ID accountingEntity="FP7-642">GLBSKU2307TNTCP1</ID>
</ItemID>
</Item>
<Quantity
unitCode="EA">1022.0</Quantity>
<HoldCodes>
<Code listID="HoldCode">PIHOLD</Code>
</HoldCodes>
</InventoryCountLine>
</InventoryCountBOD>
</DataArea>
</OnShowRequest>

### Name Space in BODs Published from LN

The main node for BODs that used to be published fromLN contained these XML attributes:
<SyncSalesOrder
xmlns="http://schema.infor.com/InforOAGIS/2"
xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
xsi:schemaLocation="http://schema.infor.com/Trunk/InforOAGIS
http://schema.infor.com/Trunk/InforOAGIS/BODs/Developer/SyncSalesOrder.xsd"
xmlns:xsd="http://www.w3.org/2001/XMLSchema"
releaseID="2">
The values for xmlns, xsi:schemaLocation and releaseID were fixed when they were developed (September
2009). This can be a problem if they are changing:
1
The values will change with a new schema version of the BOD.
2
During development other values can be used (for example, a reference to a 'Trunk' location) than in the
final release.
3
The standards have unfortunately appeared to be volatile.
4
Trunk' does not contain a specific schema version. The contents of 'Trunk' can change in the future.

### Non-event driven BODs

Non-event driven BODs are used for initial load of the applications that receive the BODs. With the situation
prior to the introduction of non-event driven BODs, Sync BODs can be used to update applications. A
disadvantage is that all subscribers will receive these BODs resulting in network load and unwanted Confirm
BODs for subscribers that are already up-to-date.
A non-event driven BOD is a Show BOD that will be sent to the applications specified by their Logical ID. If a
BOD should be sent to all subscribers, the Sync BOD could be used.
Note that if a new subscriber is updated with initial load, it can happen that at the same time a Sync BOD is
published. The Sync BOD can contain an update on a not yet received instance. This will be processed as an
Add.
Adaptions in LN Studio
In the LN Studio modeling environment it should be possible to model the Show event without a Get. The
current constraint checks should be removed. Also, the ShowAndPublishShowBOD method should be generated
in case "can be published" is enabled for the Show event.
The specification of the ShowAndPublishShowBOD is:
function extern long ppmmmstccc00.COMPONENT.ShowAndPublishShowBOD(
... (identifiers)
const string i.actionCode, | action code, normally 'Add' for Show BODs
const string i.documentId, | the document ID
const string i.revisionId, | the revision ID
const string i.variationId, | the variation ID
const string i.tenantId, | the tenant ID
const string i.accountingEntityId, | the accounting entity ID
const string i.locationId, | the location ID
[ long i.settings ] ) | the settings (see below)
Returns 0 (OK) or DALHOOKERROR (Error).
i.settings contains an XML with all To Logical IDs, in this format:
<Settings>
<ToLogicalId>...</ToLogicalId> (one or more instances)
...
... (may include other settings as well)
</Settings>
Adaptions in LN / Baan IV/ Baan 5.0
Outgoing Show BODs having To Logical IDs are supported. When a BOD is written to the outbox, the To Logical
ID must be specified for the Show BOD. If a BOD is sent to multiple logical IDs, it is duplicated by writing it to
the outbox for each To Logical ID separately.

### Synchronous execution in PublishEvent

For processing of a BOD, a PublishEvent is carried out in a separate BDE. This function runs in a separate
process, but has its own transaction context and runs asynchronous. If an error occurs, it is not reported.
The PublishEvent call can be configured such that the processing can be made synchronous (i.e. further
processing is suspended until PublishEvent is finished), running in the same transaction context (i.e.
uncommitted data from the parent process can be read and the data is committed when the parent process
commits), and errors can be caught in a Result message.
To enable these features the following must be put in the ControlArea of the Request:
<ControlArea synchronousCall="true" sameTransaction="true" getResult="true">
This will only work if the ControlArea also has a subnode 'localDestinationCompany'.
The attributes mean:
•
synchronousCall=true: the call is synchronous
•
sameTransaction=true: the subprocess uses the transaction context of the current process
•
getResult=true: in case of errors, they are not published but returned in a Result node (only in combination
with synchronousCall=true).
(by default all these parameters are false).
