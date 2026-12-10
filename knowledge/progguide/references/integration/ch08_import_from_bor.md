# Import from BOR

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

## Introduction

The Business Object Repository (BOR) in LN contains business object definitions. Until Enterprise Server 8.2,
the BOR was used to develop business objects for LN. From 8.3 onwards, the Integration Studio and LN Studio
are used instead.
The Business Object Repository is available in 8.3 and higher releases to allow maintenance on business
objects developed in previous versions or feature packs. It is not advised to use the Business Object Repository
for developing new business objects.
Business object definitions can partially be migrated to the LN Studio through the Import from BOR feature.
The Import from BOR feature is not designed for generating proxies or WSDL. It can however be used for that
purpose, but in that case note that:
•
Only for business objects that were created in the BOR can be imported.
•
The Import from BOR imports both the BII and the BID, while only the BID is needed for generating proxies
or WSDL.

## Preparations

The Import from BOR can only be used if you have got development authorizations. In other words, you can
only import business objects if you are also able to view the corresponding definitions in the Business Objects
(ttadv7500m000) session.
Before using the Import from BOR, specify the connection to the runtime repository in:
Window > Preferences > Infor LN JCA Connectivity
On the Runtime Repository page, specify the details of the LN environment that contains the business objects
to be imported. In the Company field, use company 000.
Finally, an interface project must be available or created to import the business object into.

## Importing from BOR

1
Right-click the project that must contain the imported definitions and select Import….
2
Select BOR from Runtime Repository and click Next.
If the connection to the LN environment is set up correctly (see Preparations on page 122), you will get a
list of all business objects existing in the BOR. The same business object name may occur multiple times,
if multiple versions of the business object exist.
3
Select the business object you want to import. You can select multiple business objects, but do not select
different versions of the same business object to avoid overwriting.
4
Click Finish to start the import.

## After the Import

Note:  The imported definition is just a starting point for remodeling the BID and BII.
The Import from BOR does not import all aspects for a business object as modeled in the BOR. This is caused
by the differences between the model as used in the BOR and the model as used in the LN Studio.
Basically the following aspects are imported:
•
The complete BID including the used data types.
•
The tables used in the business object as defined in the BOR.
•
The BII, including the attribute implementations for the attributes and the attribute implementations
that map directly to table columns. For calculated attribute implementations, the mapping is set to ‘not
applicable’.
Some examples of limitations:
•
Complex mappings (using calculations) are not imported. Also ‘used attributes’ are not defined. Attribute
implementations for calculated attributes will get type ‘notApplicable’.
•
A number of constructions that were allowed in the BOR cannot be used in the LN Studio. For example,
business objects can be modeled without a component, the name of the main component can differ from
the business object name, and the structure of components and attributes can be different per method.
•
Usually a BID is independent of the implementation. So for example, the data types used in the BID do
not have a native data type specified. The data types used in the BII must have a native data type. When
using the Import from BOR
•
The imported definition does not always follow the (naming) conventions that are used when defining
a business interface in the LN Studio from scratch.
Consequently, after importing you must adapt the BID as needed, complete the BII, and solve problems
(warnings or errors) as reported.

## Compatibility at Runtime

To some extent, the Business Object Layer (BOL), which is the business object runtime based on the BOR is
compatible with the business object runtime as generated from the LN Studio.
However, migration to the LN Studio cannot always be done without any impact on the interface at runtime.
For example:
•
As mentioned in After the Import on page 123, some interfaces allowed in the BOR cannot be defined
using the LN Studio.
•
Event publishing functions have changed. In Enterprise Server 8.2, PublishChanges, UnpublishChanges
and PublishList were used. These functions can still be used. But if the business object is migrated from
the BOR to the LN Studio, the new functions (SubscribeEvent, UnsubscribeEvent, SubscribeList, and
PublishEvent) must be used.
