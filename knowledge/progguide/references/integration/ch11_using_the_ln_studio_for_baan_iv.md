# Using the LN Studio for Baan IV

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

## Overview

In LN Studio, you can develop business interfaces for Baan IV.
This requires the following:
•
Specific Baan IV solutions.
•
A minimum version of the Baan IV Porting Set.
•
A minimum version of the LN Studio.
The prerequisites are documented in solution 22829846.

## Limitations

Compared to the usage for LN, the usage of the LN Studio for Baan IV has these limitations:
•
You cannot use related software projects.
•
The LN Studio for Baan IV is intended for the development of BOD business interfaces. The BDE interface
is only supported for protected implementations.
•
Baan IV does not store meta data for business objects. Therefore, you cannot use the BI importer and
the WSDL importer.
•
BDE event publishing is unavailable. Therefore, you cannot use the following methods with Baan IV:
•
PublishEvent
•
OnEvent
•
SubscribeEvent
•
UnsubscribeEvent
•
SubscribeList.
•
You can use function server implementations. However, the Form Importer is not (yet) available for Baan
IV. Therefore, you cannot import forms from Baan IV into the LN Studio.
•
You cannot use referential integrity methods (CreateRef, DeleteRef) on Baan IV.

## How to use the LN Studio for Baan IV

In general, creating BIDs and BIIs for Baan IV is similar to creating BIDs and BIIs for LN. However, take into
account that Baan IV technology differs from LN technology.
For example:
•
No DALs are available. Therefore, ensure all required business logic is included in BII hooks or in libraries
that are invoked from BII hooks.
•
Data types differ. For example, in Baan IV the UTC data type is unavailable. Separate date and time
columns are used instead of a single UTC column. To map UTC attributes to date and time columns,
create ‘on set’ and ‘on get’ hooks.
•
There is no single DAL script that encapsulates the data for a table. Therefore, you probably must invoke
the ShowAndPublish<Verb>BOD from multiple locations in the application.
In Enterprise Server, you can view existing business objects in the Business Objects (ttadv7500m000) session.
In Baan IV this session is unavailable. To delete or expire generated business objects, you must use LN Studio.
