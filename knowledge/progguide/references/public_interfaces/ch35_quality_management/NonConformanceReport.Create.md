# NonConformanceReport.Create

> Chapter: Chapter 35 Public Interfaces for Quality Management
>
> Group: Public Interfaces for NonConformanceReport
>
> Source: Infor LN Public Interfaces & Process Extensions Reference Guide (Cloud), pp. 1838-1840

```baan
DLL:   qmextncmapi
This function is available from 2026.12 (KB3680041).
Syntax: long NonConformanceReport.Create(
domain  qmncm.orgn       iOrderOrigin,
domain  tcorno           iOrder,
domain  qmpono           iOrderPosition,
domain  tcpono           iSequence,
domain  tcopno           iOperation,
domain  tcorno           iWarehouseInspection,
domain  tcpono           iWarehouseInspectionSequence,
domain  tcitem           iItem,
domain  tcedm.revi       iRevision,
domain  tcuef.effn       iEffectivityUnit,
domain  tccwar           iWarehouse,
domain  whloca           iLocation,
domain  tccom.bpid       iBusinessPartner,
domain  tccwoc           iDepartment,
domain  tccprj           iProject,
domain  tcqiv1           iQuantity,
domain  tccuni           iUnitOfMeasure,
domain  qmncm.nctp       iNonConformingType,
domain  qmncm.slvl       iSeverity,
domain  tccdis           iRejectReason,
domain  qmptc.styp       iLineType,
domain  tcyesno          iNonMaterialOnly,
domain  qmncm.svty       iNonMaterialSeverity,
domain  tcdsca           iDescription mb,
domain  tctxtn           iDescriptionText,
domain  tctxtn           iObservation,
domain  tctxtn           iAttribution,
domain  tctxtn           iObjectiveEvidence,
domain  tctxtn           iInternalText,
domain  tcyesno          iSyncToMES,
domain  tcrefa           iExternalNcrReference mb,
ref     domain  tcorno           oNonConformanceReport,
ref     domain  tcmcs.s999m      oExceptionMessage mb,
ref             long             oExceptionID )
Usage:        Expl:   Creates a Non-Conformance Report (NCMR).
Two input modes are supported:
Mode A (Order)      - pass iOrderOrigin and the order context
(iOrder / iOrderPosition / iSequence /
iOperation, ...).
Mode B (Inspection) - pass iWarehouseInspection (and its
Sequence); the Order Origin, Order, Item,
Revision and Location are derived from
the warehouse inspection.
Mode B is selected automatically when iWarehouseInspection is
filled; otherwise Mode A applies.
Mandatory input is validated up-front. All remaining field-level
rules are enforced by the qmncm100 data layer.
Pre:    The caller owns the logical transaction. A db.retry.point()
must be set up by the caller before this function is called.
This function does NOT set a retry point, so it can safely be
called from within an existing transaction (for example, from
a table extension or DAL hook).
Post:   On success a new NCMR is created within the caller's
transaction and o.non.conformance.report holds the NCMR
number. This function does NOT commit or abort; the caller is
responsible for commit.transaction() / abort.transaction()
based on the return value.
Input:  iOrderOrigin     - Order Origin. Mandatory in Mode A; derived
from the inspection in Mode B.
Possible values are:
qmncm.orgn.not.appl        - Not Applicable
qmncm.orgn.purchase        - Purchase Order
qmncm.orgn.purchase.man    - Purchase Order (Manual)
qmncm.orgn.purchase.sched  - Purchase Schedule
qmncm.orgn.sales           - Sales Order
qmncm.orgn.sales.man       - Sales Order (Manual)
qmncm.orgn.sales.sched     - Sales Schedule
qmncm.orgn.production      - Production Order
qmncm.orgn.production.man  - Production Order (Manual)
qmncm.orgn.product.sched   - Production Schedule
qmncm.orgn.product.asc     - Assembly Order
qmncm.orgn.product.asc.man - Assembly Order (Manual)
qmncm.orgn.transfer        - Transfer Order
qmncm.orgn.transfer.man    - Transfer Order (Manual)
qmncm.orgn.enterprise.plan - Enterprise Planning
qmncm.orgn.service         - Service Order
qmncm.orgn.maint.sales     - Maintenance Sales Order
qmncm.orgn.maint.work      - Maintenance Work Order
qmncm.orgn.batch.repair    - Batch Repair Order
qmncm.orgn.call            - Service Call
qmncm.orgn.stor.insp       - Storage Inspection
qmncm.orgn.warehouse.inv   - Warehouse Inventory
qmncm.orgn.inv.insp        - Inventory Inspection
qmncm.orgn.project         - Project
qmncm.orgn.project.man     - Project (Manual)
qmncm.orgn.proj.contract   - Project Contract
iOrder           - Origin Order. Mandatory in Mode A unless the
origin is Not Applicable, Storage Inspection
or Warehouse Inventory.
iOrderPosition   - Order Position. Mandatory for the origins that
require it (see data model).
iSequence        - Sequence. Mandatory for the origins that
require it when order and position are filled.
iOperation       - Operation. Mandatory for Production when the
order is filled and the sequence is zero.
iWarehouseInspection
- Warehouse Inspection (Mode B).
iWarehouseInspectionSequence
- Warehouse Inspection Sequence. Mandatory when
iWarehouseInspection is filled.
iItem            - Item. Derived when not supplied.
iRevision        - Engineering Item Revision.
iEffectivityUnit - Effectivity Unit.
iWarehouse       - Warehouse.
iLocation        - Location.
iBusinessPartner - Business Partner. Mandatory for the
purchase/sales origins (see data model).
iDepartment      - Department. Mandatory for the origins that
require it (see data model).
iProject         - Project.
iQuantity        - Quantity. Must be greater than zero for a
Production NCR that has an operation, unless
iNonMaterialOnly is Yes.
iUnitOfMeasure   - Unit of Measure. Mandatory when an item
applies.
iNonConformingType
- Non-Conforming Type. Optional
iSeverity        - Severity. Optional
iRejectReason    - Reject Reason. Optional
iLineType        - Line Type (service/maintenance). Default is
Not Applicable.
iNonMaterialOnly - Non-Material Only. Default No.
iNonMaterialSeverity - Severity for a non-material NCR.
iDescription     - Description. Not mandatory at creation.
iDescriptionText - Description long-text handle. Optional.
iObservation     - Observation.Long-text handle. Optional
iAttribution     - Attribution.Long-text handle. Optional
iObjectiveEvidence
- Objective Evidence.Long-text handle. Optional
iInternalText    - Internal Text.Long-text handle. Optional
iSyncToMES       - Synchronise to Infor MES. Default No.
iExternalNcrReference - External Non-Conformance reference.
Output: oNonConformanceReport   - The created Non-Conformance Report
number.
oExceptionMessage       - The last message if any message is
found. If more than one message is
given, these are present in the
oExceptionID.
oExceptionID            - An ID that refers to the exception
information. Use the functions in
Exception to get all relevant
information.
Return: 0       - Non-Conformance Report created successfully.
<> 0    - Non-Conformance Report could not be created.
```
