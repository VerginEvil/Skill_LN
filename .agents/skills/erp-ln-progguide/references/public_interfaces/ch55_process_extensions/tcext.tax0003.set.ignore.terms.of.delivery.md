# tcext.tax0003.set.ignore.terms.of.delivery

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for Tax
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2379-2380

```baan
Syntax: long tcext.tax0003.set.ignore.terms.of.delivery(
domain  tcncmp           i.financial.company,
domain  tcccty           i.tax.lookup.country,
domain  tcmcs.cste       i.tax.lookup.state,
domain  tctax.oorg       i.tax.origin,
domain  tcitem           i.item,
domain  tcatse           i.attribute.set,
domain  tctax.gscc       i.goods.and.service.category,
domain  tctax.potp       i.point.of.title.passage.category,
const   domain  tcccty           i.countries() fixed,
const   domain  tcmcs.cste       i.states() fixed,
const   domain  tcezty           i.economic.zone.types() fixed,
domain  tcyesno          i.use.extended.tax,
ref     domain  tcyesno          o.ignore.terms.of.delivery )
Usage:        Expl:   Use this method to determine, based on customer specific logic,
whether the Terms of Delivery must be ignored while looking up
the tax code for a transaction.
Pre:    Process Extension Instance Tax.Handling is implemented and the
method tcext.tax0003.set.ignore.terms.of.delivery is activated.
Post:   o.ignore.terms.of.delivery is filled by the extension.
Input:  i.financial.company             - Financial Company
i.tax.lookup.country            - Tax Lookup Country
i.tax.lookup.state              - Tax Lookup State
i.tax.origin                    - Tax Origin
i.item                          - Item
i.attribute.set                 - Attribute Set
i.goods.and.service.category    - Goods and Service Category
i.point.of.title.passage.category
- Point Of Title Passage
Category
i.countries                     - Countries     (array)
i.states                        - States        (array)
i.economic.zone.types           - Economic Zone Types (array)
arrays have 11 elements
1           |* Ship-from
2           |* Ship-to
3           |* Buy-from
4           |* Sold-to
5           |* Invoice-from
6           |* Invoice-to
8           |* Service Location
7           |* Department
9           |* Point of Title Passage
10          |* VAT-from
11          |* VAT-to
i.use.extended.tax              - Use Extended Tax
Output: o.ignore.terms.of.delivery      - Ignore Terms of Delivery
Return: 0               - success
DALHOOKERROR    - error situation
Note: If DALHOOKERROR is set or a technical error occurs when
calling this Process Extension the system ignores that and continues
the flow as if the extension does not exists at all.
```
