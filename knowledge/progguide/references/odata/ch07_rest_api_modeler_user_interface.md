# REST API Modeler user interface

> Source: `Infor LN OData REST API Development Guide (Cloud) 23-11-2026.pdf`

You can navigate through the application using the side and split menu for easy access to all sections.
Side menu
The application features a side menu that facilitates navigation to different sections. The side menu includes
these sections:
•

## Container

•

## Entity Types

•

## Complex Types

•

## Actions

•

## Enum Types

•

## Functions

•

## Type Definitions

•

## Included Services

Split menu
Each section, except for Container, includes a split menu listing the elements for that section. When you
navigate to a section from the side menu, such as Entity Types or Complex Types, the first element is
automatically selected, and its content is displayed on the right side of the split menu.
To search for an element, specify some characters in the search box.
Main header
This section displays the title and other important information.
Error indicator
Displays the number of errors when the service is saved. Hover over the indicator to view detailed error
information in a tooltip.
Build
Displays the build number along with the release date.
Documentation Mode
If an element is available within a Container, Entity Types, Complex Types, Functions, or Actions section, a
Documentation Mode option is displayed in the top-right corner next to the Create New, Save, and Delete
buttons.
Documentation Mode
Controls whether the element is displayed in a documentation-focused view or the standard view.
•
ON: Displays only documentation-focused fields.
•
OFF: Displays all fields.
Description
Provides a textual explanation of the element, property, or parameters, offering additional context about
purpose and usage.
Note: The Description column in the grid is maintained through a pop-up that includes a rich-text editor
and a Save button.
Documentation Status
Indicates the completeness of the documentation for the element and fields. The status icon uses two colors:
Green (Complete) and Grey (Incomplete).
Documentation status is available at these levels:
•
Element Level
Indicates the documentation completeness of the selected element. The status automatically changes
to green when all documentation-focused fields are filled for the element.
•
Grid Level
Indicates the documentation status of the Description column in the grid. After completing the
description, the user must explicitly click the status icon to mark it as complete or incomplete.
Create New, Copy-Paste, Save, and Delete
If an element is available within a section, these buttons are displayed at the top right corner:
Create New
Used to create an element in the section.
Copy-Paste
The Copy button is used to copy the currently selected element to the clipboard. The Paste button creates
a new element from the copied data with "_copy" appended to the name. The pasted element appears as
an unsaved entry, allowing the user to review or modify it before saving. Copy-paste also works across
different tabs or service instances, enabling reuse of definitions between services.
Note:  Currently, copy-paste is available only for complex types and calculated properties (inside entity
types).
Save
Used to save the service. This button is enabled only when all mandatory fields contain valid data.
Note:  If any errors occur, they will be shown in the error indicator.
Delete
Used to delete the data.

## Expose to AI

The Expose to AI check box is a configurable setting in the REST API Modeler. It determines whether the entity
types‘ Standard Actions - Insertable, Updatable, Deletable - and Actions are visible to and executable by AI
consumers through the LN OData MCP Server.
By default, the standard action Insertable and Actions are exposed, meaning Expose to AI is selected. The
standard actions Updatable and Deletable are not exposed by default, meaning Expose to AI is cleared.
Developers can adjust this setting as required. At runtime, the MCP server uses these settings to exclude
unexposed operations from metadata responses and prevent AI-invoked calls to restricted actions.

## Container

A container is a collection of resources that exposes data and operations. It groups related entities and
operations, helping you understand the service's structure and capabilities.
You can modify the container details, such as Name and Exclude in Service Document, and save the changes
by clicking the Save button at the right top corner.
Entity Sets
Entity sets are collections of entities identified by a specific name. For example, the Customers entity set
contains customer entities. An entity's key uniquely identifies the entity within an entity set. Entity sets provide
entry points into the data model.
Entity sets include this data:
•
Name: The unique identifier used to call the entity data from the endpoints.
•
Type: The type of the entity.
•
Exclude in Service Document: If this check box is selected, the entity set is designed for indirect access
through navigation (referencing) rather than direct access via the REST API. If this check box is cleared,
the entity set is intended for direct access via the REST API.
•
Optimistic Concurrency: If this check box is selected, multiple users can access data transactionally,
while preventing inconsistencies and accidental changes to already-modified data.
•
Property Path (optional): Applies to Optimistic Concurrency and is a collection of properties that is
used to calculate the Etag value.
•
Deep Insert Support: If this check box is selected, deep insert is supported, creating an entity along with
its related entities using the appropriate inline representation.

## Functions

Functions are operations without side effects that can support further composition, such as additional filter
operations, functions, or actions. The OData service displays a list of callable unbound functions, which can
be called directly from the service root URL.
Functions include this data:
•
Name: The unique identifier used to call the function from the endpoints.
•
Function: The type of the function.
•
Entity Set (Optional): The entity set that is returned by the function (applicable only when the function
returns an entity or a collection of entities).

## Actions

Actions are operations that permit side effects, like data modification, and cannot be further composed to
prevent non-deterministic behavior. The OData service displays a list of callable unbound actions.
Actions include this data:
•
Name: The unique identifier used to call the action from the endpoints.
•
Action: The type of the function.
•
Entity Set (Optional): The entity set that is returned or affected by the action (applicable only when the
action returns an entity or a collection of entities).

## Entity Types

Entity types are named structured types with a key. They define the named properties and relationships of
an entity. The key is formed from a subset of the entity type's primitive properties, such as CustomerId,
OrderId, and LineId.
Entity types include this data:
•
Name: The unique identifier for the entity type.
•
Binding: The mapping between the OData property and the LN field.
Restrictions / Standard Actions / Subset Filter
This collapsible section includes restrictions, actions, and a subset filter.
Restrictions
Restrictions are used to control the accessibility and security of data entities.
•
Readable: Determines whether the entity set is readable.
•
ReadableByKey: Determines whether the entity set is readable by key.
Standard Actions
Standard actions are used to perform CRUD operations on entities.
•
Updatable: To update an entity, select the Active check box. Optionally, you can select the Use DLL
Function check box and provide the DLL and Function name to execute the specified dll function. If the
Use DLL Function check box is cleared, an update is handled by directly calling the Data Access Layer.
•
Insertable: To insert into an entity, select the Active check box. Optionally, you can select the Use DLL
Function check box and provide the DLL and Function name to execute the specified dll function. If the
Use DLL Function check box is cleared, an update is handled by directly calling the Data Access Layer.
•
Deletable: To delete from an entity, select the Active check box. Optionally, you can select the Use DLL
Function check box and provide the DLL and Function name to execute the specified dll function. If the
Use DLL Function check box is cleared, an update is handled by directly calling the Data Access Layer.
•
Expose to AI: See Expose to AI on page 16.
Subset Filter
A subset filter functions similarly to a WHERE clause in SQL, enabling users to filter data based on specified
criteria and retrieve only the matching records during a read action. This helps prevent the exposure of
irrelevant data. For example, when reading the current parameters from the Generic Parameters (tcgen000)
table, the revision records of previous changes are not relevant. In this scenario, the subset filter (tcgen000.indt
= 0) is applied to exclude such records.
Properties
Properties are similar to table columns, defining the individual data elements that an entity type can contain.
Properties include this data:
•
Sequence: The sequence of the property.
•
Active: Indicates whether the property is active or not.
•
Binding: The mapping between the OData property and the LN field.
•
Name: The unique identifier for the property within the entity type.
•
Description: A textual explanation of the property, providing more context or details about its purpose
and usage.
•
Type: The data type of the property, such as Edm.String, Edm.Int32, and Edm.Boolean. This defines what
kind of data the property can hold.
•
Format: The expected format of the property value, such as date format.
•
Collection: Indicates whether the property is a collection of values (like an array) rather than a single
value. This is used for properties that can hold multiple entries.
•
Nullable: Indicates whether the property can have a null value. If selected, the property can be blank. If
cleared, it must always have a value.
•
Unicode: Indicates whether the property supports Unicode characters.
•
Default Value: The initial value assigned to the property during an insert if no other value is provided.
•
Domain: Specifies the mapping to an enum in LN.
•
Computed: A computed value for this property is generated by the server logic on both insert and update.
•
Computed Default Value: If no value is provided on insert, a non-static default value is generated.
When you select a property, these options are displayed at the right top corner of the property grid table:
•
Delete: Used to delete the property from the entity.
•
Activate: Used to set an inactive property to active.
•
Deactivate: Used to set a property to inactive.
At the top right corner of the property grid toolbar, these buttons are available:
Add Property
Used to add the property to the Entity Type properties.
More Options (…)
•
Row Height: Used to change the height of the row or change the view of the property table. These options
are available: Extra Small, Small, Medium, and Large.
•
Filter: The Show filter row option hides and shows the filter row of the property table. The Clear filter
option clears all the applied filters.
At the bottom of the properties table, this kind of information can be displayed:
•
Entity field sequence change is allowed only when the Seq. column is sorted in ascending order.
It is stated here that you can reorder the fields in the entity property only if their sequence numbers (Seq)
are in ascending order, like 1, 2, and 3.
•
Inactive property sequences: 1, 5.
It is stated here that sequence numbers 1 and 5 are currently inactive.
Calculated Properties
The REST API Modeler for LN supports calculated properties, defined using expressions for simple logic or
backend DLL functions for advanced calculations. These can be added directly to the API model and evaluated
at runtime without changing the database schema.
Calculated properties include this data:
•
Name: The unique identifier for the calculated property within the entity type.
•
Description: A textual explanation of the calculated property, providing more context or details about
its purpose and usage.
•
Type: The data type of the property, such as Edm.String, Edm.Int32, and Edm.Boolean. This defines what
kind of data the property can hold.
•
Kind: Select Expression or Function.
•
Expression: The value of the calculated property can be read by adding the expression to the SELECT
clause of the main SQL query when fetching data. For more complex logic, select Function. In that
case, you must already have defined a 3GL function that calculates/retrieves the value of the calculated
property.
•
Function: The user must already have defined a 3GL function that calculates/retrieves the value of
the calculated property.
•
Expression: Available if Kind is set to Expression. At runtime, the expression is added to the SELECT
clause of the main query. In KB2924522 on the Infor Customer Portal, see the Programmer's Guide for
details on what can be included in the SELECT clause of a query. You do not need to bind the value
manually—this is handled automatically by the OData runtime.
•
DLL: Available if Kind is set to Function. Specify the DLL code that contains the function that calculates
the value of the calculated property.
•
Function: Available if Kind is set to Function. Specify the function name that calculates the value of the
calculated property. The 3GL function must meet these criteria:
•
It must return a long value: 0 means successful and any other value means an error. You can set error
messages using dal.set.error.message()
•
It must have a single output (reference) argument of the domain specified in the Domain field. This
argument must be assigned the value of the calculated property.
•
LnType: Indicates the basic type of the value that is returned by the function (available if Kind is set to
Function). You can select an LnType from a list, which only shows values that are in accordance with the
value of the Type field. For example, if you select the type Edm.String, only LnType String is available.
But if you choose Edm.Duration, you can select Long and Double.
•
Input Fields: Select and specify the fields of the Entity Type's table that are used in the 3GL function to
calculate the value of the calculated property (available if Kind is set to Function).
•
Collection: Select this if the value of the calculated property is an array.
•
Elements: Indicates the number of elements in the array (available if Collection is selected).
•
Domain: Specify the domain of the calculated value. If Kind is set to Expression, the domain is used when
retrieving the value while fetching data from the table. If Kind is set to Function, the domain must match
that of the function’s output argument.
Navigation Properties
Navigation properties represent relationships between entity types, similar to foreign keys in a database.
They enable users to link different entity types. For example, a "Customer" has a navigation property to
"Orders," allowing access to all orders for that specific customer.
Navigation properties include this data:
•
Sequence: The sequence of the navigation property.
•
Name: The unique identifier for the navigation property within the entity type.
•
Type: The type of the target entity type.
•
Reference Type: The type of the navigation property.
•
Empty/Blank: Indicates that the entity referred to by the navigation property is present in the current
company and the mapping between the fields of the referring entity and the referred-to entity does
not require implementation via a DLL function.
•
Inter-Company: Indicates that the entity referred to by the navigation property is present in a different
company.
•
Soft-Reference: Indicates that the entity referred to by the navigation property cannot be directly
modeled in the LN OData Modeler and must be implemented via a DLL function. A soft reference is
typically used when the 'from' and 'to' fields differ in number or type. For example, if the 'from' entity
type has a property 'Session', while the 'to' entity type has individual properties for 'Package',
'Module', and 'Session', then the DLL function converts a single session code to the individual package,
module, and session components.
•
Inter-Company: Identifies the entity property that contains the company number where the reference
is present (applicable if the Reference Type is set to Inter-Company).
•
Soft-Reference DLL: The name of the dll (applicable if the Reference Type is set to Soft-Reference).
•
Soft-Reference Function: The name of the function within the dll (applicable if the Reference Type is
set to Soft-Reference).
•
Nullable: Indicates whether the property can have a null value. If selected, the property can be blank. If
cleared, it must always have a value.
•
Collection: Indicates whether the navigation property is a one-to-many relation.
•
ContainsTarget: Can be set to true or false, with the default being false. If set to true, the referenced
entity or entities are considered part of the referring entity. These entities cannot exist independently of
the containing entity. For example, order line entities are contained in an order header entity.
•
onDeleteAction: The action the service will perform on related entities when the entity for which the
navigation property is defined is deleted.
•
Cascade: Deleting the source entity will also delete the related entities.
•
None: A DELETE request on a source entity with related entities will fail.
Note:  If no element is specified in onDeleteAction, the service's action cannot be predicted by the
client and may vary for each entity.
At the bottom of the navigation properties table, this information can be displayed: Navigation properties
sequence change is allowed only when the Seq. column is sorted in ascending order. This means you
can reorder the fields in the navigation property only if their sequence numbers (Seq) are arranged in ascending
order, such as 1, 2, and 3.
The navigation properties' table grid shows additional information about the mapping columns. You can
expand the grid by clicking the + symbol and collapse the grid by clicking the – symbol.
The grid includes this data:
•
Properties: Contains the name and binding of the source entity.
•
Referenced Property: Contains the name and binding of the target entity.
•
Constraint: Indicates that a referential constraint exists, ensuring that the value of the navigation property
exists in the referred entity set.
Note:  You can add a new row by clicking Actions > Add Row in the top right corner.
You can create a new navigation property by clicking the Add Navigation Property button, which will display
a popup with these fields:
•
Name: The unique identifier for the navigation property within the entity type.
•
Entity Type: Select the target entity type.
•
Reference Type: Select the type of the navigation property (Empty/Blank, Inter-Company, or
Soft-Reference).
•
Inter-Company: If the Reference Type is set to Inter-Company, specify the inter-company property.
•
DLL: If the Reference Type is set to Soft-Reference, specify the dll.
•
Function: If the Reference Type is set to Soft-Reference, specify the function within the dll.
•
Properties: Select the mapping columns from the source entity type.
•
Add: Click this button to create a navigation property.
Included Enum Types
Included enum types refer to enumerations that are used within an entity type to provide a set of named
values. For details, see Enum Types on page 25.

## Complex Types

Complex types are keyless, named structured types composed of a set of properties. These value types cannot
be referenced outside their containing entity. They are often used as property values within an entity or as
parameters for operations.
•
Name: The unique identifier for the complex type.
Properties
Properties specify the individual data elements that a complex type can contain.
Properties include this data:
•
Sequence: Defines the sequence of the property.
•
Name: The unique identifier for the property within the complex type.
•
Description: A textual explanation of the property, providing more context or details about its purpose
and usage.
•
Type: The data type of the property, such as Edm.String, Edm.Int32, and Edm.Boolean. This defines what
kind of data the property can hold.
•
Format: The expected format of the property value, such as date format.
•
Collection: Indicates whether the property is a collection of values (like an array) rather than a single
value.
•
Nullable: Indicates whether the property can have a null value. If selected, the property can be blank. If
cleared, it must always have a value.
•
Unicode: Indicates whether the property supports Unicode characters.
You can create a new property in the complex type by clicking the Add Property button. Consequently, a
new empty row is created in the properties grid table.

## Actions

Actions are operations that permit side effects, like data modification, and cannot be further composed to
prevent non-deterministic behavior.
Actions include this data:
•
Name: The unique identifier for the action.
•
DLL: The name of the dll.
•
Function: The name of the function within the dll.
•
Format: The expected format of the property value, such as date format.
•
IsBound: If this check box is selected, the action is bound, meaning it can be called as a member of an
instance of that type. If this check box is cleared, the action is unbound, meaning it can be called as a
static operation.
•
Expose to AI: See Expose to AI on page 16.
•
Return Type: The return type of the action, such as Edm.String, Edm.Int32, and Edm.Boolean, which
defines the type of data the action returns.
•
Ln Type: The mapping between the LN return type and modeler return type.
•
Collection: Indicates whether the return value is a collection of values (like an array) rather than a single
value.
Parameters
Parameters specify the individual data elements that an action can pass as a parameter.
Parameters include this data:
•
Name: The unique identifier for the parameter in the action.
•
Type: The data type of the parameter, such as Edm.String, Edm.Int32, and Edm.Boolean. This defines
what kind of data the parameter can hold.
•
Ln Type: The mapping between the LN type and modeler type.
•
Collection: Indicates whether the parameter is a collection of values (like an array) rather than a single
value.
•
Format: The expected format of the parameter value, such as date format.
•
Nullable: Indicates whether the parameter can have a null value. If selected, the parameter can be blank.
If cleared, it must always have a value.
You can create a new parameter in the action by clicking the Add Parameter button. Consequently, a new
empty row is created in the parameter grid table.

## Enum Types

Enumeration (enum) types are named primitive types that consist of named constants with underlying integer
values.
Enum types include this data:
•
Name: The unique identifier for the enum type.
•
Binding: The mapping between the OData property and the LN field.
•
Underlying Type: The underlying type of an enum type (Edm.Int32 or Edm.Byte).
•
IsFlags: Indicates whether the underlying type of an enum is a flag (bitset). If this check box is selected,
the type is Edm.Int32. If this check box is cleared, the type is Edm.Byte.
Constants
Constants are fixed, predefined values that an enum can hold.
Constants include this data:
•
Active: Indicates whether the constant is active.
•
Name: The unique identifier for the constant in the enum type.
•
Description: A textual explanation of the constant, which provides more context or details about its
purpose and usage.
•
Value: A fixed value for the constant.
Note:  You can add a constant in the enum type by clicking the Add Constant button.

## Functions

Functions are operations without side effects that can support further composition, such as additional filter
operations, or other functions.
Functions include this data:
•
Name: The unique identifier for the function.
•
DLL: The name of the dll.
•
Function: The name of the function within the dll.
•
Format: The expected format of the property value, such as date format.
•
IsBound: If this check box is selected, the function is bound, meaning it can be called as a member of an
instance of that type. If this check box is cleared, the function is unbound, meaning it can be called as a
static operation.
•
Return Type: The return type of the function, such as Edm.String, Edm.Int32, and Edm.Boolean, which
defines the type of data the function returns.
•
Ln Type: The mapping between the LN return type and modeler return type.
•
Collection: Indicates whether the return value is a collection of values (like an array) rather than a single
value.
Parameters
Parameters specify the individual data elements that a function can pass as a parameter.
Parameters include this data:
•
Name: The unique identifier for the parameter in the function.
•
Type: The data type of the parameter, such as Edm.String, Edm.Int32, and Edm.Boolean. This defines
what kind of data the parameter can hold.
•
Ln Type: The mapping between the LN type and modeler type.
•
Collection: Indicates whether the parameter is a collection of values (like an array) rather than a single
value.
•
Format: The expected format of the parameter value, such as date format.
•
Nullable: Indicates whether the parameter can have a null value. If selected, the parameter can be blank.
If cleared, it must always have a value.
You can create a new parameter in the function by clicking the Add Parameter button. Consequently, a new
empty row is created in the parameter grid table.

## Type Definitions

Type definitions are named primitive types that can replace primitive typed properties, for example within
property definitions.
Type definitions include this data:
•
Name: The unique identifier for the type definition.
•
Underlying Type: The underlying type of a type definition, such as Edm.String, Edm.Int32, and
Edm.Boolean.
•
Unicode: Indicates whether the type definition supports Unicode characters.

## Included Services

Included services are existing services that are imported into the current service. The features of these included
services can be used within the current service.
Included services include this data:
•
Refresh: Re-fetches all type definitions from included services, updates the Unicode and Nullable status
throughout the entire service, and adds all type definitions to the Type Definition lookup option.
•
Package: The package to which the service belongs.
•
Module: The module to which the service belongs.
•
Service: The name of the service.
•
Preview: Click this button to view the service in a read-only/view-only mode.
