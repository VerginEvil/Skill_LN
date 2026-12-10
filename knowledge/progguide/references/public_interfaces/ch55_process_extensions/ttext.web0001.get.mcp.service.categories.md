# ttext.web0001.get.mcp.service.categories

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for MCP
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2170-2171

```baan
Syntax: boolean ttext.web0001.get.mcp.service.categories(
const           string           i.service(),
ref             string           o.categories() )
Usage:        Expl:   Use this method to return a comma separated string of MCP
categories for a given OData Service.
An OData Service may belong to a single or multiple categories.
E.g. a master data service for business partners can fall into
both the Common Master Data and the Sales categories.
You define categories for a service by assigning a comma
separated string to the o.categories output argument. You MUST
use str.assign() to do the assignment. You can use concat$() to
create the comma separated string, like this:
str.assign(o.categories, concat$(",",
"Sales",
"Common Master Data"))
You can check for parts of the given OData service name to
determine what category the service belongs to. E.g. if all
services in module txabc belong to category Sales you can do
the following:
on case i.service(3;3)
case "abc":
str.assign(o.categories, "Sales")
return(true)
endcase
If however you need to be more specific you can also use
str.startswith() or just check for the complete service name:
on case i.service(3;3)
case "abc":
|* see if the service starts with a certain prefix
if str.startswith(i.service(7), "Purchase") then
str.assign(o.categories, "Procurement")
return(true)
endif
if str.startswith(i.service(7), "Sales") then
str.assign(o.categories, "Sales")
return(true)
endif
|* or just match the complete service name
if i.service(7) = "ProjectPlanning" then
str.assign(o.categories, "Project Management")
return(true)
endif
|* in some cases a service belongs to multiple
|* categories
if i.service = "BusinessPartners" then
str.assign(o.categories, concat$(",",
"Common Master Data",
"Sales"))
return(true)
endif
break
endcase
Pre:    -
Post:   -
Input:  i.service       - a service name, like txabc.SalesOrders
Output: o.categories    - a comma separated list of categories;
you MUST use str.assign() to assign the
categories;
you can use concat$() to create the comma
separated string
Return: true    - the given service is known
false   - the given service is unknown
```
