# BOD.GetSpecificValueFromNodeArray

> Chapter: Chapter 31 Public Interfaces for BOD & BDE
>
> Group: Public Interfaces for BOD
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1713-1714

```baan
DLL:   tcextbodapi
This function is available from 2026.11 (KB3691635).
Syntax: long BOD.GetSpecificValueFromNodeArray(
ref     domain  tcmcs.long       iXmlNode(),
domain  tcmcs.str132     iElementName,
domain  tcmcs.s512m      iElementValue mb,
domain  tcmcs.str132     iAttributeName,
domain  tcmcs.str132     iAttributeValue,
domain  tcmcs.str14      iDomainCode,
ref     domain  tcmcs.s512m      oValue mb,
ref             boolean          oValueIsSet,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   This function retrieves the value of a specific element from an array
of XML nodes. This element can be specified through the element name
and optionally through a specific element value and/or a specific
attribute value.
Example 1:
<Specification>
<Property>
<NameValue name="A">X1</NameValue>
</Property>
<Property>
<NameValue name="B">Y1</NameValue>
</Property>
</Specification>
<Specification>
<Property>
<NameValue name="C">X2</NameValue>
</Property>
<Property>
<NameValue name="D">Y2</NameValue>
</Property>
</Specification>
iXmlNode             = array with Specification nodes
iElementName         = "NameValue"
iElementValue        = ""    |* not searching for a specific value
iAttributeName       = "name"
iAttributeValue      = "C"
iDomainCode          = ""    |* not checking o.value against domain
oValue               = "X2"
oValueIsSet          = true
Example 2:
<DocumentReference type="Shipment">
<DocumentID>
<ID>100_WHS001578</ID>
</DocumentID>
</DocumentReference>
<DocumentReference type="CustomerPurchaseOrder">
<DocumentID>
<ID>36974526C</ID>
</DocumentID>
</DocumentReference>
iXmlNode             = array with DocumentReference nodes
iElementName         = "?<DocumentID><ID>"
iElementValue        = ""    |* not searching for a specific value
iAttributeName       = "DocumentReference.type"
iAttributeValue      = "CustomerPurchaseOrder"
iDomainCode          = "tccorn"      |* checking o.value against
|* domain tccorn
oValue               = "36974526C"
oValueIsSet          = true
Pre:    NA
Post:   NA
Input : iXmlNode                - Array with XML nodes to search in. Mandatory.
iElementName            - The name of the element from which the value
must be read. The name of the element may be
supplied as a path (see example 2). Mandatory.
iElementValue           - If supplied, the output argument oValue is
returned only if its value matches the value
of iElementValue.
iAttributeName          - Used together with iAttributeValue to search
based on a specific attribute value. If
iAttributeName is not an attribute of
iElementValue, but is an attribute of another
element in the XML node, the iAttributeName
should be prefixed with the name of the
related element (see example 2).
Mandatory if iAttributeValue is supplied.
iAttributeValue         - If supplied, the value is read from the element
for
which an attribute exists with name equal to
iAttributeName and value equal to
iAttributeValue.
Mandatory if iAttributeName is supplied.
iDomainCode             - Domain code. If supplied, the element value
is checked against the domain definition and
an error is returned if the value does not match
the domain definition.
Output: oValue                  - The value that is extracted from the
node.
oValueIsSet             - Indicator if the value was extracted from
the node.
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0                       - OK.
<> 0                    - Error occurred.
```
