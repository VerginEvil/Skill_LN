# Testing a service before Check-In and Commit

> Source: `Infor LN OData REST API Development Guide (Cloud) 23-11-2026.pdf`

You can test an API during its development phase. Specifically, you can test it:
•
While it is checked out.
•
After it is checked in, before it is committed.
Prerequisites
Before testing an API in development, make sure to complete these prerequisites:
•
Activate the new API for the relevant companies.
•
Ensure your LN user account has an API identity.
•
In the AMS Parameters (ttams0100m000) session, verify if API authorizations are enabled.
•
If API authorizations are enabled, ensure your API identity is authorized for the new API.
See the Infor LN Enterprise Server Library (Cloud) and select Administrator > REST API Administration.

## Testing APIs that are in development

1
Start the OData REST APIs (ttadv2570m700) session.
2
Select Set REST Platform Runtime Context on the Actions menu.
The Set Runtime REST context (ttadv2270m700) session is started.
3
Specify the fields in the Set Until and Set For sections and click Set.
4
Test APIs that are in development using the API documentation or tools like Postman. You can test the
APIs for the specified companies until the specified Maximum Duration (sec) has elapsed.
For details, see the Infor LN Enterprise Server Library (Cloud) and select Administrator > REST API
Administration.
