# tcext.bod0003.get.invoiceline.documentreference.type.and.documentid

> Chapter: Chapter 55 Process Extensions
>
> Group: Process Extensions for InvoiceBOD
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 2145-2146

```baan
Syntax: long tcext.bod0003.get.invoiceline.documentreference.type.and.documentid(
domain  tcncmp           i.financial.company,
domain  tctran           i.transaction.type,
domain  tcgld.docn       i.invoice.number,
domain  tciseq           i.invoice.line,
domain  tcmcs.str25      i.ln.stnd.type.value,
domain  tccorn           i.ln.stnd.id.value mb,
ref     domain  tcmcs.str25      o.doc.ref.type,
ref     domain  tccorn           o.doc.ref.id mb )
Usage:        Use this method to program the custom logic that defines the content
of the InvoiceLine/DocumentReference@type attribute and the
InvoiceLine/DocumentReference/DocumentID/ID element in the
InvoiceSalesFP8BOD. Multiple occurrences of DocumentReference can be published
in the InvoiceLine node; this method is specifically for the DocumentReference
occurrence that is published for the Customer Order Number (for which the
DocumentReference@type attribute is "CustomerPurchaseOrder"). This occurrence
is used by Infor LSP for the Italian FatturaPA e-invoice format to set the
order reference or contract that is the basis for the CIG and CUP codes.
Input:
- i.financial.company   - the Financial Company for which the InvoiceBOD
is published (cisli310.sfcp)
- i.transaction.type    - the Transaction Type of the BOD (cisli310.tran)
- i.invoice.number      - the Invoice Number of the BOD (cisli310.idoc)
- i.invoice.line        - the Invoice Line of the BOD (cisli310.line)
- i.ln.stnd.type.value  - the standard LN value for the
DocumentReference@type attribute
- i.ln.stnd.id.value    - the standard LN value for the
DocumentReference/DocumentID/ID element
Output:
- o.doc.ref.type        - the value to be published in the
DocumentReference@type attribute. Allowed
values:
1. "CustomerPurchaseOrder"
2. "Contract"
- o.doc.ref.id          - the value to be published in the
DocumentReference/DocumentID/ID element
Return empty values in both output arguments if
the standard LN logic should be used. Either both
output arguments should be set, or both output
arguments should be empty.
return:
- 0                 - OK
- DALHOOKERROR      - not OK
```
