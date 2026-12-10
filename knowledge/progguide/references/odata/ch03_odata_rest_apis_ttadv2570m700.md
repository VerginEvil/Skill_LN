# OData REST APIs (ttadv2570m700)

> Source: `Infor LN OData REST API Development Guide (Cloud) 23-11-2026.pdf`

Use this session to view and maintain OData REST APIs.
To start this session, in the Infor LN menu, navigate to Tools > REST API Management > OData REST APIs.
Actions menu
These options are available:
Select Current Activity
Starts the Select Current Activity (tlprj0140m000) session in which you can select an activity. You can also
create a new activity.
Check-Out
Checks out the OData REST API. You must check out the OData REST API in the current activity before you
can modify it. If the OData REST API is not present in an activity, this action copies it to the current activity.
Check-In
Checks in the OData REST API. You must check in the OData REST API before other users can use the OData
REST API. Only the user who checked out the OData REST API can check it in. Check-In does not remove the
OData REST API from the activity.
Undo Check-Out
If the OData REST API is checked out, this action removes any changes and reverts to the last saved version.
Only the user who checked out the OData REST API can undo the check-out. This action is only available if
Software Configuration Management (SCM) is enabled for extensibility.
Modeler
Starts the REST API Modeler for LN for the selected OData REST API. If the OData REST API is checked out,
you can modify the configuration.
Commit
Commits all changes to the OData REST API in the activity and makes it available for all users.
Remove from Activity
Reverts any changes made to the OData REST API in the current activity to the previously committed version.
If the OData REST API was never committed, it will be removed.
View Model
Use this option to view the technical XML description of the selected OData REST API.
Set REST Platform Runtime Context
Starts the Set Runtime REST context (ttadv2270m700) session in which you can set the runtime context
for the current activity.
