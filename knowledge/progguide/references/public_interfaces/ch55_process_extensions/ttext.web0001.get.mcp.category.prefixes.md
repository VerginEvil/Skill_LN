# ttext.web0001.get.mcp.category.prefixes

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for MCP
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2168-2170

```baan
Syntax: boolean ttext.web0001.get.mcp.category.prefixes(
const           string           i.category(),
ref             string           o.prefixes() )
Usage:        Expl:   Use this method to return a list of service prefixes for a given
MCP category.
A prefix consist of the first N characters of OData Service
names. A prefix is used to filter OData Services so that when an
AI Agent wants to know what services belong to a category, only
the services of which the name starts with the prefix of that
category are retrieved.
You define prefixes by assigning a comma separated string to the
o.prefixes ouput argument. You MUST use str.assign() to do the
assignment. You can use concat$() to create the comma separated
string.
Example 1:
Suppose you have 4 OData Services in package tx, module abc:
txabc.SalesOrders
txabc.SalesQuotations
txabc.PurchaseOrders
txabc.PurchaseRequisitions
The Sales services must be assigned to (standard LN) category
Sales. The Purchase services must be assigned to (standard LN)
category Procurement.
Then for i.category "Sales" o.prefixes must become "txabc.Sales"
and for i.category "Procurement" o.prefixes must become
"txabc.Purchase", as follows:
on case i.category
case "Sales":
str.assign(o.prefixes, "txabc.Sales")
return(true)
case "Procurement":
str.assign(o.prefixes, "txabc.Purchase")
return(true)
default:
return(false)
endcase
Example 2:
Suppose all services of module abc belong to the same category
Sales. Then the prefix can just be: txabc
on case i.category
case "Sales":
str.assign(o.prefixes, "txabc")
return(true)
default:
return(false)
endcase
Example 3:
Suppose service txabc.SalesOrders and service
txdef.SalesQuotations belong to the Sales category. Then the
prefix becomes: txabc.Sales,txdef.Sales.
on case i.category
case "Sales":
str.assign(o.prefixes, "txabc.Sales,txdef.Sales")
return(true)
default:
return(false)
endcase
Example 4:
The prefix can also be complete service names:
on case i.category
case "Sales":
str.assign(o.prefixes, concat$(",",
"txabc.SalesOrders",
"txdef.SalesQuotations"))
return(true)
default:
return(false)
endcase
Pre:    -
Post:   -
Input:  i.category      - a category, like Procurement, Sales,
or a custom category
Output: o.prefixes      - a comma separated list of prefixes;
you MUST use str.assign() to assign the
prefixes;
you can use concat$() to create the comma
separated string
Return: true    - if the given category is a known category
false   - if the given category is unknown
```
