# Creating a Business Interface Implementation for LN

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

Chapter 2: Creating a Business Interface Implementation
for LN
Basically, the process for modeling business interface implementations is the same for any application server.
For example, you can start from a specified business interface definition (BID), import the required table
definitions from the application server, define the mapping in the business interface implementation (BII),
and generate the implementation for the application server.
Or you can import the required table definitions from the application server, generate a default BID and BII,
adapt the BID and BII to your needs, and generate the implementation for the application server.
This chapter mainly contains information that is specific for LN.

## Products and Compatibility

### Overview

Until Enterprise Server 8.2, the Business Object Repository (BOR) was used to develop business objects for
LN. From 8.3 onwards, the Integration Studio or LN Studio is used instead. The BOR is available in 8.3 and
higher releases to allow maintenance on business objects developed in previous versions or feature packs.
Only synchronous methods can be used for BOR-based business objects.
It is not advised to use the BOR for developing new business objects. Business object definitions can partially
be migrated to the LN Studio through the Import from BOR feature, see Import from BOR on page 122.
Studio-based business objects can be developed and deployed as follows:
Runtime
Enterprise Server
Studio
Integration 6.2
(‘OpenWorld’ Adapter for LN)
8.3 or higher
Integration Studio 6.1
Synchronous and
asynchronous BDEs
8.4.2 or higher
LN Studio 10.4
Runtime
Enterprise Server
Studio
ION
8.4.2 or higher
LN Studio 10.4
Asynchronous BOD
messages (See Imple-
menting OAGIS BODs
for LN on page 126)
Focusing only on development, the compatibility is as follows:
Enterprise Server 8.4.2
or higher
Enterprise Server 8.3,
8.4 or 8.4.1
Enterprise Server 8.2
or lower
Supported
Supported
Unsupported
Integration Studio 6.1
Supported
Unsupported
Unsupported
LN Studio 10.4
Important
The matrices mentioned before are independent of the LN application release (feature pack) that is used. For
example, Enterprise Server 8.4.2 can be used in combination with the FP3 applications, which allows you to
use either Integration Studio 6.1 or LN Studio. However, extensions on FP3 that are created using the LN
Studio can only be deployed on environments using Enterprise Server 8.4.2. When developing a generic
integration solution that must be available for all FP3 sites, use Integration Studio 6.1 instead, because those
sites can use Enterprise Server 8.3.
Additionally, WSDL is only available in LN for business objects that were generated from the LN Studio. This
WSDL is used in the LN Connector for Web Services.

### Licensing and Product IDs

The LN Studio client is not licensed. Instead, the licensing is checked on the LN application server.
Basically, two product IDs are used:
•
For development an LN Studio license (10146) is needed. Additionally, a development license for LN is
needed.
•
For using business objects at runtime, an Adapter license (7056) is needed.
Development Licensing
When using the Business Object repository (BOR) the following licenses are needed:
Notes
Required Product ID(s)
User Task
A development license is needed.
7033 (Business Data Entity Modeler)
or 7105 (LN Studio) or 10146 (LN
Studio)
Modeling business objects in
the BOR (session
ttadv7500m000)
Notes
Required Product ID(s)
User Task
A development license is needed.
7034 (Business Data Entity Imple-
mentation Generator for LN) or 7105
(LN Studio) or 10146 (LN Studio)
Generating a BOL from the BOR
(using the ‘Convert BOR to run-
time’ command)
Note:  In Enterprise Server 8.3 or higher, only use the BOR for maintaining existing business objects. New
business objects must be developed using the LN Studio.
When using the LN Studio the following licenses are needed:
Notes
Required Product ID(s)
User Task
None
•
Modeling a BID, BII etc. in
the LN Studio
•
Generating client proxies
or WSDL
•
Import BID from LN
•
Import WSDL from LN
A development license is needed.
For the import from BOR also the
availability of the package’s
sources is required. Also when im-
porting a BI the user must be autho-
rized for LN source code. Addition-
ally the user must be authorized
for Tools if the business object is
in a Tools package.
7105 (LN Studio) or 10146 (LN Studio)
•
Table Importer
•
Form Importer
•
Module Importer
•
Import from BOR
•
Import a BI from LN
7105 (LN Studio) or 10146 (LN Studio)
Generating an implementa-
tion from the LN Studio into
LN
Runtime Licensing
At runtime, the license checks are the same for all business objects, independent of their origin (BOR,
Integration Studio 6.1 or LN Studio).
Notes
Required Product ID(s)
User Task
Adapter 2.7 does not work with
Enterprise Server 8.1 or lower
7013 (Open Architecture Adapter 2.6
for LN) or 7056 (Open Architecture
Adapter 2.7 for LN, Integration 6.2,
ION LN Adapter)
Using a BDE or BOD business
object at runtime
Notes
Required Product ID(s)
User Task
Only relevant for BOR-based busi-
ness objects, when using the BOI
Studio to create so called 'BOL-
based BOIs' (through 'Import from
BOR')
7035 (Business Data Entity Reposito-
ry)
Retrieving meta data from the
BOR at runtime

## Using the Table Importer

### Preparations

To use the Table Importer, you must have development authorizations. You can only import tables if you can
view them in the Table Definitions (ttadv4520m000) session.
To use the Table Importer, a connection to the runtime repository is required:
•
If you use LN Studio with an Infor LN 10.4 server, related software projects can be defined in the LN Studio
preferences. If a related software project is defined for your interface project, the importer uses the
runtime address of the software project.
For details about related software projects, see these topics:
•
"Defining a default set of related software projects" in the LN Studio online help and the  Infor LN
Studio Administration Guide.
•
"Creating an interface project" in the LN Studio online help.
•
If no related software projects are defined, you must specify the connection to the runtime repository.
For details, see "Defining connectivity settings" in the  Infor LN Studio Administration Guide.
Finally, an interface project must be available or created to import the table(s) into. See "Creating an interface
project" in the LN Studio online help.

### Importing Tables

1
Right-click the project that must contain the imported definitions and select Import.
2
Select the Table option and click Next.
A list of available tables in the LN environment will appear if the connection to the LN environment is set
up correctly (as explained earlier). The list is based on the user’s package combination. You will not see
tables from packages or package versions that are not included in the package combination.
3
Select the table(s) you want to import.
4
Click Finish to start the import.

## Modeling the Business Interface Implementation

### Overview

A number of things must be taken into account when creating a BII for LN. The LN Implementation Generator
will check many constraints automatically, but not all. The most important constraints are described in the
following section.

### Component and Attribute Implementations

Identifiers
If a component is mapped to a table, then the identifying attributes for that component must be mapped to
the identifying columns of the table.
Aggregated Components
If the parent or child component is mapped to a table then:
•
Unrelated attribute implementations must be defined for each identifying attribute that is not linked to
the component’s identifiers but is related to the identifier of a parent component.
•
An aggregation relation must be defined. The relationship implementation attributes in that aggregation
relation must relate to identifying columns of the parent and child. Each of the parent’s identifiers must
be used in that aggregation relation.
•
Calculated attributes must not be used to define an aggregation relation. Relations between components
must always be defined at the ‘inside’. For example, a public identifying attribute is used for a component
which is mapped to two internal identifiers in the component implementation. In that case, the internal
identifiers must be used in the aggregation relationship to child component implementations.
Duplicate Component Names
In the LN Studio a ‘Public Name’ element is available for components in a BID. If filled, this will be used as the
name in the public interface (tag in request and response XML). If the public name is empty or missing, the
component name will be used for that.
The Component.name (including BusinessInterfaceDefinition.name) identifies the component. It will always
be filled for a component. In LN it is used for generating variable and function names, including those used
in the protected interface. But in the public interface, the public name will always be used if available.
From an LN point of view, the use of duplicate component names is possible for both BODs and BDEs. However,
the proxies (Java or .Net) as generated for the BDEs may or may not support this.
Non-Root Tables
When using a non-root table, the preferred situation is having the identifier of the non-root table match the
identifier of the root table. In that case there is a one-to-one aggregation relation between the tables. However,
more complex situations are supported, as described in Modeling BIIs for Complex Cases on page 105.
Data Types
Every attribute implementation must have a data type specified, except when it is linked directly to a table
column or implemented through an association. A data type that is used in a BII must always have a native
data type that contains an existing LN domain.
If standard conversion is applicable (UTC, boolean, enumerate, or text) then the public data type must match
that conversion, unless a conversion hook is specified. If no standard conversion is applicable then public
data type must match the native data type (domain), unless a conversion hook is specified.
Data Types having Dimensions
In the LN Studio, repeatable attributes are modeled by setting the ‘dimensions’ for a data type. Repeatable
attributes are attributes that can occur multiple times within their parent. This concept is comparable to
array columns as used in the LN data model.
In a business interface implementation, the following can be modeled for LN:
•
One-to-one mapping:
Use an attribute having n dimensions, use an array column having the same number dimensions, use an
attribute implementation having the same number of dimensions. In theory an attribute (and attribute
implementation) can have more dimensions if it is input-only. And an attribute (and attribute
implementation) can have fewer dimensions if it is output-only. But these situations are unsupported in
a one-to-one mapping. In such cases a calculation (see below) must be used instead.
•
Element mapping:
Use an array column (data type of table column has multiple dimensions) and map one or more elements
to attribute implementations. This is done through the ‘Additional Instructions’ property. For example,
a table has a column prcs (Prices). Three attributes are defined, being costPrice, localPrice and
cataloguePrice. These attributes must be mapped to the first three array elements of the prcs column.
In that case, map costPrice to column prcs and in the Additional Instruction for the attribute
implementation, fill in “1”. For localPrice fill in “2” and for cataloguePrice use “3”. The attributes and
attribute implementations use a data type with no dimensions. Only the table column will use dimensions.
•
Using a calculation:
•
On get hook, calculated attribute implementation has dimensions, and used attributes have no
dimensions.
•
On get hook, calculated attribute implementation has dimensions, and used attributes have one or
more dimensions.
•
On get hook, calculated attribute implementation has no dimensions, and one or more used attributes
have multiple dimensions
•
On set hook, attribute implementation has multiple dimensions, and used attributes have no
dimensions.
•
On get hook, attribute implementation has multiple dimensions, and used attributes have one or
more dimensions.
•
On set hook, attribute implementation has no dimensions, and one or more used attributes have
multiple dimensions
It is not possible to map a repeatable attribute directly to separate rows of a table for the component. For
example, component Order maps to the Order table. Attribute Order.note having multiple dimensions maps
to the rows of an OrderNotes table. In such case, the note attribute implementation must be implemented
using an on get and on set hook, which reads and updates the table (through its DAL).
The same domain can be used in LN for table fields with or without dimensions. In that case multiple datatypes
are needed, one for every combination of domain (native data type) and dimensions value. Each data type
must have a unique name, but the native data type will then be the same. For example:
Datatype having 3 dimensions
Datatype without dimensions
ppmmmvalu3 (or any other name)
ppmmmvalu (or any other name)
Datatype
ppmmmvalu
ppmmmvalu
Native data type
3
empty
Dimensions
When using repeatable attributes, the constraint are applicable for LN:
•
In case of a ‘one-to-one mapping’, the value of the dimensions property must match.
•
In case of an ‘element mapping’, the specified element must exist. In other words, the element must be
greater than 0 and less than or equal to the number of elements for the array column.
•
If filled, the dimension must always contain a number. Other values (including for example
multi-dimensional arrays such as “10, 20”) are not allowed.
•
A dimension can only be used for a leaf attribute. So it cannot be used for a ‘complex’ data type or for an
attribute group.
•
A qualifier cannot be repeatable.
A repeatable attribute can be defined as dynamic by setting the dimension to 0. In that case the number of
repeatable elements does not need to be known at beforehand. This is useful for processing incoming BODs.
Developing Hooks
The use of dimensions impacts the interface for hooks.
For set/get hooks, the interface is for example, an on set hook defined for an attribute implementation 'note'
having dimension 5. Three used attributes are specified. The first attribute 'optionalNote' has no dimension
and the other ones ('extraNotes' and 'numbers') have dimension 2. The last one ('numbers') is a long array,
while the other ones are strings.
In that case the hook content for the on set hook is for example:
if i.optionalNote.iSet then
o.note(1,1) = i.optionalNote
else
io.note.isSet(1) = false
endif
o.note(1,2) = i.extraNotes(1,1)
o.note(1,3) = i.extraNotes(1,2)
o.note(1,4) = str$(i.numbers(1))
o.note(1,5) = str$(i.numbers(2))
return(0) | OK
Note that strings have an extra dimension.
For method hooks (before/on/after get/set), the interface is comparable.
This is an example of a before execute hook:
if not i.code.isSet(1) or not i.code.isSet(2) then
io.cancel = true
endif
return(0) | OK
This is an example of an on execute method hook:
#pragma used dll oppmmmdll0001
return( ppmmmdll0001.calculate.quantites.and.add.notes(i.item, i.item.isSet,
i.description(1,1), i.description.isSet(1),
i.description(1,2), i.description.isSet(2),
io.quantity(1), io.quantity.isSet(1),
io.quantity(2), io.quantity.isSet(2),
o.note(1,1), io.note.isSet(1),
o.note(1,2), io.note.isSet(2)) )
Protected Interface for Repeatable Attributes
In LN, the protected interface is implemented using setters and getters instead of function parameters.
In case of dimensions, arrays are not used, because then you cannot set or get individual elements. If element
n is set, the other elements must not be set. Instead, an additional parameter is used for the element number.
However, internally arrays are used for the corresponding ‘bl’ variables.
For a ‘normal’ attribute implementation, a setter function has this interface:
function extern
long ppmmm.bl999st00.set.MyComponent.myAttribute(
const domain ppmmm.str1 i.value
For an array attribute implementation, the setter function will have this interface:
function extern
long ppmmm.bl999st00.set.MyComponent.myAttribute(
long    i.element,
const domain ppmmm.str1 i.value)
In the same way, the getter function will have this interface:
function extern
long ppmmm.bl999st00.get.MyComponent.myAttribute(
long    i.element,
ref  domain ppmmm.str1 o.value)
Protected Associations and Protected Methods
You can model association relationships in the BII, and you can model methods in the BII for which no
corresponding method exists in the BID. See the LN Studio online help for more information.
When generating an LN implementation, protected methods will not only get a protected interface in the
generated 'st' library, but also an XML-based interface in the generated 'sb' library. You can forward a request
XML from a public method to a protected method
Using checksums in BDEs to prevent data corruption
In integrations, BDEs are used for synchronizing data between the outside world and LN. When modifying
data using BDEs, the data is not locked as in a regular LN transaction. Between two subsequent BDE calls (for
example a Show to retrieve the data and a Change to modify), the business object data can be modified within
LN without invoking the BDE. This can result into data corruption.
A mechanism to prevent this data corruption is to apply checksum checking. The BDE is extended with a
checksum attribute for each component. When a Change request is performed, it will be checked if the
business data has left the same in the meantime by calculating the checksum. The checksum can be determined
by performing the Show method.
If the checksum differs, the integration application can report "Record changed by other user" and perform
a new Show to refresh the data. The user can retry then.
Code generation
For each component having a Change method, two functions are generated that calculate the checksum.
function string <ComponentName>.CalculateChecksum()
Returns the checksum as a single-byte string of length 40.
The checksum is based on all table fields linked to an attribute implementation of all tables that are used
within the component or one of its ancestors. These table fields are concatenated into one single string and
passed to function calculate.checksum() that uses the Portingset SHA functions to calculate a checksum.
function string <ComponentName>.CalculateChecksumRB()
Returns the checksum as a single-byte string of length 40.
The checksum is based on the complete record buffer of all tables that are used within the component or one
of its ancestors. These table buffers are encoded and use the Portingset SHA functions to calculate a checksum.
Using the Checksum check
In the model: model a public calculated attribute for the checksum for each relevant component and implement
it in the this way:
Datatype: a string with length 40.
In the OnGet hook: invoke the CalculateChecksum method for the component and assign it to the checksum
attribute, for example:
o.checksum = Items.CalculateChecksum()
In the BeforeExecute hook: check the old value of the checksum (provided via the change request) and return
an error if the values do not match. For example:
if i.checksum.isSet and (strip$(i.checksum) <> Items.CalculateChecksum()) then
dal.set.error.message("@Instance changed by other user!")
io.cancel = true
endif
return(0)
Note:  If the provided checksum calculations are not sufficient (for example, a calculation based on a DLL
call may be involved or some particular fields may be sufficient), you can write your own checksum functions
based on the functions that are generated by LN Studio and call calculate.checksum() to calculate the actual
checksum as 40 character single-byte string.
Customizations in LN Business Interfaces
Standard business interfaces for LN (both BODs and BDEs) can be customized by including custom data (either
from customer-defined fields or from 'normal' customizations) in a standard business interface.
The LN Studio model is extended, to enable the developer of standard business interfaces to define where
customized data must be included. For example, select a 'UserArea' element for each business interface
definition component.
The customer can create a 'customization library' specifying the columns that must be included in the business
interface.
The solution is limited to simply including data for custom table columns (including customer-defined fields)
in both incoming and outgoing messages. The data is always included in the designated elements (such as
UserArea elements). The customer cannot use other existing but unused BOD elements. Also table columns
that have a reference to other tables cannot be used.
Customer-defined fields and normal columns are added to an existing business interface. The custom data
is handled in the List, Show, Create and Change methods. The standard business interface can be changed
and regenerated without impacting the customization.
Using custom data in a Business Object
When including custom data in an existing business object (either BDE or BOD), use a customization library.
With a customization library you can extend the business object to handle:
•
data from table columns that are standard inLN , but not used in the BDE/BOD
•
data from table columns that are created as a customization;
•
data from so-called 'customer-defined fields' (CDF), which are defined through the Customer-Defined
Fields (ttadv4194m000) session.
You can create customizations without updating or merging them when a new version of the standard is
installed. A new version of a BDE or BOD can be delivered, for example in a solution or a new feature pack.
Installing such a new version does not overwrite the customization. In fact, the customization usually does
not have to be changed at all.
Exceptional situations in which the customization must be changed:
•
An interface change in the BDE/BOD that breaks the compatibility, such as removing a component.
•
Changing the implementation of a BDE/BOD in such a way that the table containing the custom data is
not used anymore by the implementation.
Additionally, if the customization element is changed for a component then the customization library will
still work, but the customization data will be included in the new location instead of the old location. This
will impact the other application that communicates with LN through BDEs or BODs.
Creating a customization library
To create a customization library:
1
Create a new customization library in your customization VRC.
The customization library code is comparable to the two generated libraries, except that it uses 'cc'
instead of 'sb' or 'st'. For example, if your implementation identifier is ppmmm123 then the customization
library will be ppmmmbl123cc00. A customization library can only be created in a customization VRC. It
will never be a part of the standard.
2
Copy the template into the new library.
For example, if your implementation identifier is ppmmm123, then open the ppmmmbl123sb00 library.
Copy the lines between (but excluding) "#ifdef CUSTOMIZATION_LIBRARY" and "#endif |
CUSTOMIZATION_LIBRARY" to your new ppmmmbl123cc00 library.
3
For each component that requires custom data, specify the required fields using the addTableField() and
addCdfField() methods.
The parameters to be used in addTableField() and addCdfField():
•
elementName (string): the name that must be used to identify the element in the business object
data XML.
•
tableCode (string): the code of the table that contains the custom data to be included.
•
columnName or cdfName (string): the name of the table column or customer-defined field. Note that
customer-defined fields have a prefix ('cdf_') in the table column name. Do not include this prefix in
the cdfName.
•
dataType (string): the data type of the column or customer-defined field.
These data types can be used:
•
String
•
Integer
•
Numeric
•
Date (for UTC date/time)
•
DateOnly (for Date without time)
•
Checkbox
At Runtime
The custom data is included in a predefined way in the custom data element.
For example, if a customization library contains:
case "Order":
| Custom data element for this component is Order.Header.UserArea.
| Fill in your table fields here.
| You can use data from one of the following table(s):
| ppmmm123.
addTableField("CustomDate", "ppmmm123", "cdat", "Date")
addCdfField("SomeNotes", "ppmmm123", "cstr", "String")
addCdfField("CustomNumber", "ppmmm123", "cnum", "Integer")
addTableField("MyFlag", "ppmmm123", "flag", "Checkbox")
addTableField("MyAmount", "ppmmm123", "amnt", "Numeric")
break
Then the XML as used to contain the BOD/BDE data will contain for example:
<UserArea>
<Property>
<NameValue name="ln.cust.CustomDate" type="DateTimeType">2009-06-24T14:00:00Z</NameValue>
</Property>
<Property>
<NameValue name="ln.cust.SomeNotes" type="StringType">Customer-specific order notes</NameValue>
</Property>
<Property>
<NameValue name="ln.cust.CustomNumber" type="IntegerNumericType">10</NameValue>
</Property>
<Property>
<NameValue name="ln.cust.MyFlag" type="IndicatorType">true</NameValue>
</Property>
<Property>
<NameValue name="ln.cust.MyAmount" type="NumericType">25.95</NameValue>
</Property>
</UserArea>
The custom data is handled automatically for:
•
BDE List/Show response.
•
Events or BODs that are published using one of the ShowAndPublish methods.
•
Standard BDE Create and Change methods, and for incoming BODs that are handled through these
methods.
The custom data is not handled for other methods. It is also not handled for List, Show, Create and Change
methods that have a specific batch implementation through an on execute hook.
Custom data will not be handled if the corresponding database row does not exist. This can be the case if a
component is mapped to two tables, while a row is not mandatory for the secondary table.
Prerequisites
The BOD/BDE component must have an element marked as the location for custom data. This element can
have any name (for BODs it will usually be 'UserArea'), and it must be either an anyType or an attribute group.
Only one custom data element can be used per component. The generated customization library template
indicates for which components a custom data location is defined. If no component has a custom data location
defined, no customization library template will be generated.
Only columns of tables that are used in the BII for the component can be used.
The custom data must not be in a text or blob column.
Customization Library Template
Template code for the cc library is generated in the sb library. The template contains assisting defines to
invoke the tlbctinterface library, including error handling. Additionally, some (commented) example code is
included to demonstrate how to use the customization library. All data types that can be used are documented.
For example, when generating the runtime for a ppmmm800 business object the template can contain:
|##############################################################################
|################### Customization Library part ###############################
|##############################################################################
| Customization library for the Order business object.
| Do not use compile flag CUSTOMIZATION_LIBRARY. This flag is used to escape
| the code below, because it is not a part of the ppmmmbl800sb00 library.
| You copy the code below to the ppmmmbl800cc00 in your customization VRC
| and use it as a starting point for a customization library.
#ifdef CUSTOMIZATION_LIBRARY
|------------------- DO NOT CHANGE THIS PART ----------------------------------
| Template for ppmmmbl800cc00 (Order)
| Template generation date: 26-Feb-2009 16:45:25
#pragma used dll "otlbctinterface"
#define initialize()
^ retl = tlbctinterface.cust.initialize(o.xml)
^ if retl <> 0 then
^  return(retl)
^ endif
#define addTableField(elementName, tableCode, columnName, dataType)
^ retl = tlbctinterface.cust.add.element(o.xml, elementName,
^     tableCode, columnName, dataType)
^ if retl <> 0 then
^  return(retl)
^ endif
#define addCdfField(elementName, tableCode, cdfName, dataType)
^ addTableField(elementName, tableCode, "cdf_" & cdfName, dataType)
| Use addTableField to include data for a table field as defined in the
| data model. This could be a customer-specific table field, or a table
| field that exists in the standard, but is not yet used in the business object.
| Use addCdfField to include data from a customer-defined field in the
| business object. Customer-defined fields are maintained in the
| Customer-Defined Fields (ttadv4194m000.) session.
|
| The parameters to be used are:
| 1. elementName (string): the name that must be used to identify the
|    element in the business object data XML.
| 2. tableCode (string): the code of the table that contains the custom
|    data to be included.
| 3. columnName or cdfName (string): the name of the table column or
|    customer-defined field. Note that customer-defined fields have a
|    prefix ('cdf_') in the table column name; this prefix must NOT be
|    included in the cdfName.
| 4. dataType (string): the data type of the column or customer-defined
|    field.
|    The following data types can be used:
|    - "String"
|    - "Integer"
|    - "Numeric"
|    - "Date"
|    - "DateOnly"
|    - "Checkbox"
|
| Some examples:
| addTableField("CustomDate", "ppmmm001", "cdat", "Date")
| addCdfField("CustomNote", "ppmmm001", "note", "String")
| addTableField("CustomAmount", "ppmmm001", "camn", "Numeric")
| addCdfField("NumberOfDeviations", "ppmmm001", "cdev", "Integer")
| addTableField("Checked", "ppmmm001", "cchk", "Checkbox")
|------------------- Custom implementation ------------------------------------
function extern long ppmmm.bl800cc00.get.additional.elements(
const string i.component.path,
ref long o.xml)
{
DLLUSAGE
Desc Define the additional elements (columns) for a component.
Input i.component.path - the component path.
Output return value - 0 (OK) or DALHOOKERROR (one or more DAL error
messages are set)
o.xml - if return value is = 0: an xml structure containing
the details on custom fields (if any)
ENDDLLUSAGE
long retl  | return value to be checked
initialize() | do not remove this line
on case i.component.path
case "Order":
| Custom data element for this component is Order.Header.UserArea.
| Fill in your table fields here.
| You can use data from one of the following table(s):
| ppmmm800.
| For example:
|addTableField("CustomDate", "ppmmm800", "cdat", "Date")
|addCdfField("AdditionalNote", "ppmmm800", "note", "String")
break
case "Order.OrderLine":
| Custom data element for this component is Order.OrderLine.UserArea.
| Fill in your customized table fields here.
| You can use data from one of the following table(s):
| ppmmm801, ppmmm802.
| Custom data from the ppmmm802 table will only be used when a
| corresponding row exists in that table.
| For example:
|addTableField("CustomDate", "ppmmm801", "cdat", "Date")
|addCdfField("AdditionalNote", "ppmmm801", "note", "String")
break
| no custom data location available for component "Order.OrderLine.SubLine"
default:
| Nothing
endcase
return(0) | OK
}
Feature Pack Independent BIIs
BODs and BDEs for LN are often implemented for multiple LN feature packs, such as FP6, FP7, etc.
Implementations of the same interface can be created for Baan IV and Baan 5.0
Solution in the Generated Code
In case of data model differences between the feature packs or versions, multiple business interface
implementations (BIIs) can be created in the LN Studio. However, this requires additional development efforts
and makes maintenance more expensive. For that reason it is advisable to create a single BII and use that to
generate the runtime in multiple feature packs or versions. Or generate the BII in a separate package and use
a single version of that package in combination with multiple application versions.
However, in new application versions new table columns may be introduced. If those table columns are used
in the BII, the BII cannot be generated for the older versions, in which the table columns are missing. For that
reason the LN Studio generator is enhanced. The generated code has become fault tolerant for missing table
columns.
If columns a, b and c exist in FP2 and FP5, but column d only exists in FP5, you can use a single implementation
for both feature packs. The generated code will ensure that for FP2 column d is not selected or assigned, but
for FP5 it is.
Behavior at Runtime
What happens when a table column is used in a BII, but that column is unavailable in the application version
that is used at runtime.
In case of outgoing data (such as a BDE Show response or a BOD being published):
•
An attribute implementation that is linked directly to a missing column will not be selected and will not
be set.
•
If an attribute implementation is mapped to a missing column and that attribute implementation has a
default value defined, that default value is used if the column does not exist at runtime. (Note that a
default value can only be used if the attribute implementation data type does not have multiple
dimensions.)
In case of incoming data (such as a received BOD or a BDE request):
•
No value is assigned to the missing column. The incoming data is ignored.
•
The fault tolerance deals with the situation where a column is an array (the data type has multiple
dimensions) and the column exists at runtime but it has less elements than defined in LN Studio. In that
case, the additional elements are ignored, both for outgoing and incoming data.
•
When filtering (in a List, Show, SubscribeList or SubscribeEvent request) on an attribute that is linked to
a non-existing column, the filter is handled as a postfilter. In postfiltering, missing values are regarded
as empty. A filter on Attribute1 <> "ABCD" will evaluate to true, while a filter on Attribute2 > 10 will evaluate
to false. Filters on attributes that are indirectly derived from non-existing columns though 'on get' hooks
are also handled as a postfilter (just like any filter on a calculated attribute).
Development Guidelines
The handling of missing columns is done automatically by the generated code. You do not have to adapt the
BII for this.
Note the following when developing a BII for multiple application versions or feature packs:
1
Because of the fault tolerance, errors for non-existing columns that should exist will not be detected
when generating anymore.
2
The solution will also work for Baan IV and Baan 5.0. Even though the data model differences between
Baan IV, Baan 5.0 and LN will probably not be limited to new columns in the newer versions.
3
Attribute implementations that are linked to missing columns will not be set when producing outgoing
data. If such attribute implementations are used in hooks, ensure the hook implementation can handle
that. You can use the 'isSet' boolean to check whether a value is available. For example:
if i.attribute2.isSet then
o.calculatedAttribute = i.attribute1 & i.attribute2
else
o.calculatedAttribute = i.attribute1
endif
4
For incoming data, attribute implementations are handled as usual even if they are linked to a non-existing
column, so they will be set based on the incoming data. They can be used in 'on set' hooks for another
attribute implementation, for example.
5
Usually the latest data model will be the most complete one. In case of localizations there can be situations
where no complete data model exists at any back-end. For example, a and b exist in all versions, c exists
in FP5, d does not exist in any standard FP, but does exist in a localization based on FP2. In that case the
additional column d from the localization has to be merged into the generic data model in the LN Studio.
In other words, the table in LN Studio must be the union of all versions for which the implementation is
used.
6
Check the limitations as described in the next section.
Limitations
The limitations:
1
Only missing table columns are handled in a fault-tolerant way. Missing tables are not.
2
Fault-tolerant handling is not used in these situations:
a
When a column is part of index 1.
b
When a column linked to an identifying attribute of component.
c
When a column is used in component implementation relationship.
d
When a column is used in component implementation table relationship (join of a non-root table).
e
For customized fields (see Customizations in LN Business Interfaces).
3
Attribute implementations must use a domain that exists in all application versions for which the BII is
used. If not only the column does not exist in some versions, but also the domain of that column does
not exist, the attribute implementation must use another domain. It is no problem to use a non-existing
domain in the table artifact, as long as the attribute implementations use a domain that exists in all
application versions for which the BII is used.
Note that this will result in a warning when generating the implementation
(LN constraint: Attribute implementation MyObject.MyAttributeImplementation should not have a
data type specified, because it is mapped directly to a table column
As long as you ensure the used data types (domains) in attribute implementation and column are
compatible you can ignore this warning.
4
Function server implementations are not taken into account. Note that they can have issues that are
comparable to tables: in new releases new form fields can be added.
5
The solution does not cover filter hooks.
Filter Hooks
If a field that does not exist in all feature packs is used in a filter hook, you can deal with that as follows.
Library function:
function extern boolean tcbod.dll0001.table.field.exists(
const string i.table.field )
{
DllUsage
Expl This function checks if a specified table field exists.
Input i.table.field: table field code including table, e.g. "ppmmm999.abcd"
Output n.a.
Return true  - table field exists.
false - table field does not exist.
EndDllusage

long   return.value
long   dummy.position.field.in.row
long   dummy.size.field
long   dummy.depth.field
long   dummy.type.field
long   dummy.flags
string dummy.domain.name
string dummy.default.value

return.value = rdi.column(
i.table.field,
dummy.domain.name,
dummy.position.field.in.row,
dummy.size.field,
dummy.depth.field,
dummy.type.field,
dummy.flags,
dummy.default.value )
return(return.value = 0)
}
Define in include hook:
#define PPMMM999_FLD2 "ppmmm999.fld2"
| define is needed for filter hook, because otherwise the table code is replaced if
an alias is used
Filter hook
o.hookFilter = "ppmmm999.fld1 >= 0"
if tcbod.dll0001.table.field.exists(PPMMM999_FLD2) then
| field fld2 may not exist in all feature packs, so we must check this
o.hookFilter = o.hookFilter & " and ppmmm999.fld2 = tcyesno.no"
endif
return(0)
Solution in the BII/Application
For complex data model differences (such as missing tables), a feature pack-independent BII can be created
by handling the differences in hooks.
In general, you can use this approach:
1
To reduce the efforts for implementing and maintaining BODs for LN feature packs, reuse as much as
possible. Create a specific implementation only for those parts of the BII that require a specific
implementation. Avoid duplicates of specific code. Do not copy a lot of code to adapt only a minor part.
2
Use a single BID and BII for all feature packs. Generate the runtime in a separate package having a single
version independent of the LN FP (but multiple versions for new BOD versions). Implement application
version-specific code in the application package version.
The specific DLLs in each feature pack will offer the same interface; only the implementation will be
different.
For any difference in data model (or used application DLL functions), a solution is already possible using
the current LN Studio and LN implementation generator.
Use an 'on get hook' for the field(s) that are not applicable in an older application version. In the hook,
invoke a function from an application DLL. Implement that function differently depending on the
application version.
For example in FP2
o.attribute = ""
o.attribute.isSet = false
return(0)
In FP5
select table.column:o.attribute
from table
where table.key = :i.key.attribute
selectdo
o.attribute.isSet = true
selectempty
...
selecterror
...
endselect
return(0)
If multiple columns are involved, an optimization can be implemented combining the selects for the
same table.
Pro: on BII for all LN FPs. No technology changes needed.
Con: an additional query is executed on the same table.
To be determined:
•
Using 'alternative implementations' may also help to reuse BII parts that are equal?
•
What about BID changes other than the addition of attributes, such as introduction of a new
component?
Example:
In Baan IV, two columns exist (ppmmm123.date and ppmmm123.time). In LN , one column exists
(ppmmm123.utcd).
Assume the following generic functions exist in both versions:
•
tcabc.dll0001.date.and.time.to.utc(long i.date, long i.time, ref long o.utc)
•
tcabc.dll0001.utc.to.date.and.time(long i.utc, ref long i.date, ref long i.time)
To deal with this in a version-independent manner, ensure the ppmmm123 table in LN Studio contains
three columns: date, time and utcd.
Use these attribute implementations:
•
date: maps to ppmmm123.date, uses an on set hook based on DateTime
•
time: maps to ppmmm123.time, uses an on set hook based on DateTime
•
utcd: maps to ppmmm123.utcd, uses an on set hook based on DateTime
•
DateTime: calculated using an on get hook based on date, time and utcd.
On set date:
long dummy.time
tcabc.dll0001.utc.to.date.and.time(i.DateTime, o.date, dummy.time)
return(0) | OK
On set time:
long dummy.date
tcabc.dll0001.utc.to.date.and.time(i.DateTime, dummy.date, o.time)
return(0) | OK
On set utcd
o.utcd = i.DateTime
return(0) | OK
On get DateTime
if i.utcd.isSet then
o.DateTime = i.utcd
else
tcabc.dll0001.date.and.time.to.utc(i.date, i.time, o.DateTime)
endif
return(0) | OK
Alternatively you can delegate the logic to a version-dependent library function. For this example it can
be a bit overdone, but in more complex situations this approach can be helpful. In that case the code is:
ppmmm.dll0001.get.date.from.utc.if.applicable(i.DateTime, o.date, io.date.isSet)
return(0) | OK
On set date:
ppmmm.dll0001.get.date.from.utc.if.applicable(i.DateTime, o.date, io.date.isSet)
return(0) | OK
On set time:
ppmmm.dll0001.get.time.from.utc.if.applicable(i.DateTime, o.time, io.time.isSet)
return(0) | OK
On set utcd
ppmmm.dll0001.get.utc.from.utc.if.applicable(i.DateTime, o.utcd, io.utcd.isSet)
return(0) | OK
On get DateTime
ppmmm.dll0001.get.utc.from.utc.or.date.and.time(i.date, i.time, i.utcd, o.DateTime, io.Date
Time.isSet)
return(0) | OK
Library ppmmmdll0001 in Baan IV
function extern ppmmm.dll0001.get.date.from.utc.if.applicable(
long i.utc,
ref long o.date,
ref long io.date.isSet)
{
long dummy.time
tcabc.dll0001.utc.to.date.and.time(i.utc, o.date, dummy.time)
}
function extern ppmmm.dll0001.get.time.from.utc.if.applicable(
long i.utc,
ref long o.time,
ref long io.time.isSet)
{
long dummy.date
tcabc.dll0001.utc.to.date.and.time(i.utc, dummy.date, o.time)
}
ppmmm.dll0001.get.utc.from.utc.if.applicable(
long i.utc,
ref long o.utc,
ref long io.utc.isSet)
{
io.utc.isSet = false
}
ppmmm.dll0001.get.utc.from.utc.or.date.and.time(
long i.date,
long i.time,
long i.utc,
ref long o.utc,
ref long io.utc.isSet)
{
tcabc.dll0001.date.and.time.to.utc(i.date, i.time, o.utc)
| i.utc is unused in Baan IV
}
Library ppmmmdll0001 in ERP LN, same interface but a different implementation:
function extern ppmmm.dll0001.get.date.from.utc.if.applicable(
long i.utc,
ref long o.date,
ref long io.date.isSet)
{
io.date.isSet = false
}
function extern ppmmm.dll0001.get.time.from.utc.if.applicable(
long i.utc,
ref long o.time,
ref long io.time.isSet)
{
io.time.isSet = false
}
ppmmm.dll0001.get.utc.from.utc.if.applicable(
long i.utc,
ref long o.utc,
ref long io.utc.isSet)
{
o.utc = i.utc
}
ppmmm.dll0001.get.utc.from.utc.or.date.and.time(
long i.date,
long i.time,
long i.utc,
ref long o.utc,
ref long io.utc.isSet)
{
o.utc = i.utc
| i.date and i.time are unused in ERP LN
}
Attribute Grouping
If one attribute from a group is mandatory then the group must also be mandatory. If an attribute group is
mandatory it must contain at least one mandatory attribute. If an attribute group is read-only then all its
children must be read-only.
Action Types
A standard Change method offers support for actionType qualifiers per component instance; this must not
be modeled in the BID or BII. The use of actionType component qualifiers is also supported for PublishEvent
and OnEvent. They cannot be used for standard methods other than Change, PublishEvent and OnEvent. For
the standard Change method, only the following actionType component qualifier values are allowed: ‘create’,
‘change’, ‘delete’, ‘unchanged’ or ‘createOrChange’. The ‘createOrChange’ actionType is handled top-down,
just like the ‘create’ and ‘change’ action types.
A specific method can have any actionType component qualifier; this will be handled just like any other
qualifier attribute.

### Methods and Method Arguments

Method Implementations per Component
Methods having processing scope ‘batch’ must only be implemented on the top-level component.
If a top-down or bottom-up method is implemented on a subcomponent, it must also be implemented on its
parent(s).
Method Arguments
LN does not support method arguments having scope ‘unknown’, ‘result set’ or ‘return’.
Also controlling attributes cannot be used as method arguments for LN, except for the standard controlling
attributes of standard methods, which are not explicitly defined in the LN Studio.
Method Argument Sequence
For each component, the sequence (position) of the identifying PublishEvent arguments must match sequence
of the identifying Show arguments.
Method Argument Implementations
For each method implementation having arguments, each of the component’s identifiers must be available
as a parameter (input, input/output or output, depending on the method).

### Other Guidelines

BII Names
Usually, your BII must have the same name as the BID it corresponds to. If your business interface
implementation is ‘protected’ or ‘private’ and has another name than the business interface definition, then
the business interface implementation name is used as the business object name in LN. In that case your
business object will be a protected business object, because it cannot be accessed from the outside through
the interface as specified in the BID. For details, refer to section Using Multiple Implementations on page 114.
Hooks
Using Hooks for LN on page 43 describes how to implement hooks for LN.
Modules and Procedures
Methods can be implemented using an existing module/procedure. Import the module from LN and link a
procedure it to a method implementation. Or invoke the procedure from a hook (refer to section Using
Libraries and Functions in Hooks on page 43).
Traversal by Association
Traversal by association can be used. For details, refer to section Screen Scraping using the Application
Function Server on page 105.
Tables of Type ‘Form’
Tables of type ‘form’ can be used; refer to Screen Scraping using the Application Function Server on page 105.
Name Lengths
Business object (BID or BII) names cannot be longer than 40 characters for LN. Other names cannot be longer
than 50 characters.
Internal transaction handling in Business Objects
Transaction handling for BODs and BDEs is done as a whole. It is uncommon to have an internal transaction.
For example, a transaction with an own retry point and commit to commit a part of the Business Object
handling to the database regardless if the complete Business Object action will succeed or fail. There can be
reasons to have an internal transaction within a BOD or BDE.
This can be established by using a subprocess.
Note:  Before starting the subprocess, system variable db.child.transaction (set within the Dispatcher) must
be temporarily reset by db.set.child.transaction(0). This is to avoid suppressing the transactions that are
performed within the subprocess. After starting the subprocess, db.child.transaction must be restored with
db.set.child.transaction(1). To avoid creating a subprocess for every invocation, it is advisable to reuse the
subprocess and use BMS commumication between main process and subprocess.
Miscellaneous
Method-dependent guidelines on how to implement BDE methods for LN are listed in Method-Specific
Guidelines on page 81. Guidelines for creating BIIs for complex situations are included in Modeling BIIs for
Complex Cases on page 105.

## Generating the Runtime

### Preparations

BID and BII
First make sure that the BID and BII are correct. Solve any problems reported by the LN Studio. You may need
to rebuild to view the actual list of problems (Project > Build All, or Project > Build Project).
Additionally, the BII must meet the guidelines for LN, as described earlier and in Modeling BIIs for Complex
Cases on page 105.
Authorizations
The business object runtime can only be generated if you have got development authorizations. In other
words, you can only create a business object runtime from the LN Studio if you are also able to create libraries
in LN.
Connectivity
To use the generator, a connection to the runtime repository is required.
•
If you use LN Studio with an Infor LN 10.4 server, related software projects can be defined in the LN Studio
preferences. If a related software project is defined for your interface project, the generator uses the
development address of the software project.
For details about related software projects, see these topics:
•
"Defining a default set of related software projects" in the LN Studio online help and the  Infor LN
Studio Administration Guide.
•
"Creating an interface project" in the LN Studio online help.
•
If no related software projects are defined, you must specify the connection to the runtime repository.
For details, see "Defining connectivity settings" in the  Infor LN Studio Administration Guide.
Implementation Identifier
The BII you want to generate must have an implementation identifier set. This code (for example ppmmm123)
is a property of the BII. The code consists of eight characters:
•
Two characters for the package code
•
Three characters for the module code
•
Three digits.
Once generated, the implementation identifier and business object name are inseparable. So the generation
will fail if:
•
The environment already contains another business object having the same implementation identifier.
•
The environment already contains the same business object name having another implementation
identifier. Also if that other business objects runtime is stored in another VRC.
To change the implementation identifier or name for an already existing business object, you must first delete
the existing business object in any version where it exists, using the Business Objects (ttadv7500m000)
session.
Version
Before generating, you must specify the version in which the business object runtime must be created. This
is only required if no related software projects are defined.
Window > Preferences > Infor LN Studio Integration > Generators > Infor LN Implementation
The Major Version, Minor Version and (optional) Subordinate Version refer to what is called the Base VRC in
LN. The available base VRCs can be viewed using the Base VRCs (ttpmc0110m000) session.
If no base VRC exists that corresponds to the VRC where you need to generate the business object runtime,
a base VRC must be created in LN.
The actual package VRC that is used is determined as follows:
•
The package is taken from the implementation identifier (mentioned earlier).
•
The VRC is taken from the Export VRC as defined in the Base VRCs (ttpmc0110m000) session.
Note:  You must have sufficient authorizations to develop in the resulting package VRC.
In Infor development, the VRC to be used is a VRC that is open for development (or maintenance). In a customer
environment, the VRC is a customization VRC, such as B61C_a_cust.

## Generating the Runtime

The business object implementation for LN is generated by right-clicking the BII and selecting Implementation
> Generate Infor LN Implementation.
When generating, the LN Implementation Generator may report violations of LN-specific constraints. Constraint
violations are likely to result in errors when generating or errors at runtime when invoking the business object
in LN.
The following happens in LN:
•
Two libraries are generated. The library code is derived from the BII’s implementation identifier.
•
A lookup entry is created, which is used at runtime to route the invocation of a business object method
to the library implementing the public interface for that business object.
Note:  If related software projects and activities are defined for your interface project, the libraries are
generated in these activities. For details, see "Creating an interface project" in the LN Studio online help.
Compilation errors in the generated libraries are reported. Usually, these compilation errors will only occur
for the hooks you included in your BII, or in case of constraint violations or problems reported by the LN
Studio. However, not all problems are reported directly to the user, in some cases the compilation error is
the only feedback you get on a problem.
Note:
If a BOR-based business object already exists in a previous version and you want to generate from the LN
Studio, the following libraries must be duplicated to the new version and set on expired:
•
sc
•
sf
•
sm
This is not done automatically! For example, if the implementation identifier is ppmmm999 then the following
libraries will be regenerated in the new version:
•
ppmmmbl999sb00
•
ppmmmbl999st00
The following libraries will not be used anymore:
•
ppmmmbl999sc00,
•
ppmmmbl999sf00
•
ppmmmbl999sm00
They must be set on expired in the new version.

### Deleting or Expiring the Runtime

Deleting an Implementation
To remove a business object runtime, right-click the BII and select Implementation > Delete Infor LN
Implementation. If related software projects are defined at the interface project, then the generated
components are removed from the used activity.
If a business object was created in the Business Objects (ttadv7500m000) session in LN, then you can remove
the business object runtime through that session. Additionally, you must then delete the libraries that were
generated for the business object. The library code is derived from the implementation identifier (business
object code). For example, for ppmmm999 these are the generated libraries:
•
ppmmmbl999sb00
•
ppmmmbl999st00
Note:  The Business Objects (ttadv7500m000) session contains a read-only Maintained in Studio check
box. If this check box is selected, then you cannot delete the business object in the Business Objects
(ttadv7500m000) session. In that case, it must be deleted in LN Studio.
The meta data (BI file) is an ‘additional file’ that is linked to the lookup entry. This file is automatically deleted
when deleting the lookup entry from the Business Object session.
Be careful when deleting software components; do not accidentally delete business objects or libraries that
are not generated from the LN Studio.
Expiring an Implementation
To expire a business object runtime, right-click the BII and select Implementation > Expire Infor LN
Implementation. If related software projects are defined at the interface project, the generated components
are expired within the used activity.
When expiring a business object runtime manually, expire the complete set of components. If you want to
expire the business object ppmmm999, also expire the following libraries and additional xml file:
•
ppmmmbl999sb00
•
ppmmmbl999st00
•
ppmmmbl999bi.xml
The latter can be expired through the Additional Files (ttadv2570m000) session.
Note:  Do not expire a business object without expiring the corresponding libraries or additional file or vice
versa. Also do not copy a business object generated from the LN Studio or one of its libraries or its additional
file to another VRC. Instead, regenerate it from the LN Studio if you require the implementation to be included
in another VRC.

### Delivery

The runtime for a business object is delivered automatically with the application package.

## Testing

### General Notes

Testing the business object runtime for LN is comparable to testing the runtime for any application server.
You can use the LN Studio test tool, use a test client, or use the application you are planning to integrate with.
The following section contains some notes related to aspects that are specific for LN.

### Testing a Changed Implementation

Note:  If you are testing a regenerated business object runtime, ensure that the previous business object
runtime is not in memory anymore.

### Event Publishing

Tracing
When testing event publishing it is advisable to use the tracing facility. Refer to section Troubleshooting on
page 39.
Regenerating Business Object Implementations
If the business object implementation is regenerated while a publisher is running, you must unsubscribe and
resubscribe. Otherwise the meta data won't match the loaded DLL objects (public/protected library).

## Troubleshooting

This section gives an overview of the Implementation in LN. When troubleshooting it will be helpful to know
what actually happens in LN. Additionally, the most common issues that may occur when generating are
discussed.

### Overview of the Implementation in LN

When generating an LN business interface implementation, the following is done in the application server:
•
The business object is registered in LN. This is done to allow the application to find the implementation
when at runtime a business object method is invoked. The registered business object is visible in the
Business Objects (ttadv7500m000) session. Business objects generated from the LN Studio are marked
as such.
•
Two libraries are generated. The code of these libraries is derived from the implementation identifier.
For example, for ppmmm999 the generated libraries will be ppmmmbl999sb00 (public interface) and
ppmmmbl999st00 (protected interface). The libraries are visible in the Program Scripts / Libraries
(ttadv2530m000) session.
Note:  Do not change the generated business object or libraries in LN, because your change will be overwritten
when regenerating.
The generated libraries contain a number of identifications. These can help to check which BID/BII and which
generator version was used to generate the runtime.

### Issues when Generating

If the generation fails, the problem is reported to the user. If a problem occurs when generating the business
object runtime, it can be one of the following types:
•
Problems in the connection to the application server. In this case, check whether the JCA connectivity
is set up correctly. See Generating the Runtime on page 35.
•
Problems in processing the template. Such problems may be caused by in incorrect model. Check whether
any problems are reported by the LN Studio and whether the constraints as specified in section Modeling
the Business Interface Implementation on page 16 are met.
•
Problems in registering the business object in the application server, such as insufficient authorizations
or an incorrect implementation identifier. Refer to section Generating the Runtime on page 35 on
prerequisites for the LN application server.
•
Compilation errors in the generated libraries. These may be caused by errors in the hooks (see Using
Hooks for LN on page 43), problems as reported by the LN Studio, or violation of constraints as specified
in section Modeling the Business Interface Implementation on page 16.
Regarding compilation errors, to have a closer look you can use the Program Scripts / Libraries
(ttadv2530m000) session in LN to analyze the problem by compiling or viewing the libraries. You can also
view the generated source in the output folder of the LN Studio project.

### Tracing Event Publishing

Event publishing means actions are taken that are invisible. So when no event arrives and no error is reported,
you don’t know what happened. Was the event generated by the application correctly? Did the event action
match the subscription? Was it skipped because of the filter or selection that was used?
To answer such questions, the tracing facility is available. When switching on tracing, a file is created showing
the event publishing activity and the objects being processed. The file contents will indicate any publisher
activity and any events being processed and/or sent. It will also be visible if an event message does not match
the event actions, filter or selection from the subscription. The trace file includes the Show request that is
used to get the component instances and attribute values for an event. In case the Show fails or gives
unexpected results, you can use that request in the LN Studio Test Tool to test or debug the Show method
using the same selection and filter.
To switch on tracing, add the following setting in your BW configuration:
-set_BOL_PUBLISHER_TRACE=/tmp/ trace_publisher
After the ‘=’, specify the file where you want the trace to be written. Make sure that you have sufficient
permissions to write a file in that location.
If you want to trace the detection of standard events and the actual publishing of all events, you must set this
in the BW that receives the SubscribeEvent request. If you want to trace application-specific events, you must
also set this in the BW where you run the application process that publishes the event. You can use two
different file names, if you wish.
Note:  The trace file as listed in the tlbct5500m000 session is the trace file as specified at the moment the
SubscribeEvent was received. The actual tracing and trace location may be different:
•
If a bshell is already running for a BDE and a SubscribeEvent request is received for the same company
and destination, then the publishing for the second BDE will get the same trace settings as the first one,
because it is done by the same bshell.
•
If all publishers for a company are stopped and a user reactivates them through the tlbct5500m000
session, then the trace setting from that user’s BW configuration is used.
Note that this allows you to change the trace settings without re-subscribing: simply start BW using the desired
trace setting, then stop all publishers for a company through the tlbct5500m000 session and then reactivate
them again. You need to stop all publishers for a company before reactivating them again, in order to stop
the bshell! After that the user’s trace settings are used.

### Debugging

Just like any other code you can debug your hooks by compiling the st library in debug mode.
Note that debugging will not work if your code runs in a bshell without a user interface. To debug when
running business object methods from the LN Studio test tool, set up your test connection without activation,
by running the ottstpjcadaemon program. Refer to the LN Studio online help for details.
Note:  If related software projects are defined for your interface project, you can set breakpoints in the
generated libraries in the activity. For details, see "Creating an interface project" in the LN Studio online help.

### Logging BOD Publishing

A log file for BOD Publishing can be created by adding environment variable BO_LOG_LEVEL (for example
-set BO_LOG_LEVEL=debug).
Log levels are:
•
Debug
•
Info
•
Warning
•
Error
Log level Debug gives the most extensive logging and log level Error only the errors. The log is written to the
file log.tlbct.trace in: $BSE/log
Example of a logging in the log file:
12-01-03[13:50:19]|DEBUG |505|ion | 55312598-15|ptlbctdisp0 | 190| Dispatcher: invoking BOD (logical
id = lid://infor.ln; message id = ID:prod.infor.com-123456789-0:1:1673:1:1)
The fields mean:
Date[Time] | Severity | Company | User | Bshell Process ID - PID | Program Script | Line | Message

### BOL_DISPCALLS

With the environment variable BOL_DISPCALLS it is possible to specify the number of Business Object
(BOD/BDE) invocations after which the processing must be refreshed. Refresh is done by closing the subprocess
when the specified number of calls has been reached. The next call will create a new subprocess. If the
environment variable BOL_DISPCALLS is not set, then refresh is done after 1000 calls (for BODs) or no refresh
is done at all (for BDEs), in the latter no subprocess is created and processing is done in the main process.
The reason behind BOL_DISPCALLS is that implementations of Business Objects can leak memory. After a
refresh, the memory is released

### BOL_AUT_PROC_WAIT

If BODs are used with automatic processing BDEs, the timeout (after which the control is given back to the
caller - the BDE process(es) will continue) can be configured with environment variable BOL_AUT_PROC_WAIT.
Default timeout (envrionment variable is not set) is 60 seconds. For timeout of 2 minutes use -set
BOL_AUT_PROC_WAIT=120, for immediate control given back (the old behavior) use BOL_AUT_PROC_WAIT=0.
