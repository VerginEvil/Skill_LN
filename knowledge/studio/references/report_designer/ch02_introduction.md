# Introduction

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

The main purpose of the Report Designer is to enable changes to the design of a 4GL application report,
without modifying the standard report or using an external reporting solution. The changes are stored as
personalizations. Therefore, the effort that is required to implement changes after the standard is updated
is reduced.
You can also generate new reports that are based on a selection of fields from the application data model.
These reports are generated in the extensibility package. You can personalize these reports in the Report
Designer, or modify them in LN Studio.

## Supported LN versions

The Report Designer is available with LN 10.5 and later. Enterprise Server 10.6 is required. The Report
Designer is only supported in LN UI.
Note:  On LN 10.5 you must re-compile the reports once with Enterprise Server 10.6 to enable them for the
Report Designer.
Devices
The report personalizations are only fully supported for devices that print from LN to PDF:
•
Devices of the Display type, if you use LN UI.
•
Devices of the File type with the Intermediate File in XML Format option enabled, that use the "XML-PDF"
argument.
•
Devices of the Document Output Management type, for report rules without report server.
To print a report to this device type, the report must have a corresponding report rule defined in the
Report Rules (ttrpi2520m000) session. The report personalization is only used if no report server is
specified in the report rule.
For details about Document Output Management (DOM), see the  Infor LN Document Output Management
User Guide.
•
Devices of the Windows Server Printer type that use the "-cloudPrinting" argument, which is the starting
point for printing to LN Transfer Service.
For options to copy the file from the LN server or to send it to a printer, see the  Infor LN Transfer Service
Administration Guide.
Printing report personalizations to other devices is not recommended as it may not produce the correct result.
For example missing images, barcodes etc.

## Reports

Reports are used in sessions to show data on the screen, or print data on a printer or another output device.
A session can have multiple reports. On a report, data such as fields and labels are available. The position of
the fields is defined in report layouts.

## Report layouts

A report layout contains the labels, fields, and lines in the desired position. Several types of layout are available.
These layouts, along with the output condition, control when their contents are printed. If multiple layouts
of the same type are printed, then their sequence number determines their output order. Thus, if both Header
10 and Header 20 are to be printed, Header 10 is displayed first on the page.
This table shows the available layout types:
Description
Layout type
This layout is printed once at the start of the report. You can use this layout to, for
example, print a title page or information about the report.
Before report
This layout is printed at the start of each page.
Header
This layout is linked to a sorted input field. It is printed whenever the value of that
field changes, and at the top of each page. You can use this layout to group data and
print details of that group. For example, a report prints Employees by Department.
This report could use a Before Field Department group to print the department details
once, and then print a list of employees.
A change in a sorted input field with a lower sequence number implies a change in
the sorted input fields with higher sequence numbers. Therefore, the layouts with
higher sequence numbers are also printed. For example, the sorted input fields are
Sales Order and Sales Order Line, in that sequence. A Before Field Sales Order Line
layout is printed when the sales order changes, even if the line number did not change.
Before Field
This layout is printed every time the application sends data to the report.
Detail
Similar to Before Field layouts, this layout is linked to a sorted input field. It is printed
when the value of that field changes, but after the entire group. You can use this
layout to show group totals.
After Field
This layout is printed at the bottom of each page.
Footer
This layout is printed once at the end of the report. If this layout does not fill the
complete page, footer layouts are also printed on this page.
After Report
When a report is printed in a right-to-left language, the report layouts are automatically mirrored horizontally.
Therefore, you can use a single report definition for both left-to-right and right-to-left printouts. When the
Report Designer receives such a right-to-left print, it mirrors the original layouts. The user interface of the
Report Designer itself is mirrored independently of the report. If the browser is set to a right-to-left language,
the user interface of the Report Designer is mirrored.

## Report input fields

The report input fields are the fields defined by the application as available for use on the report layouts,
along with domain information. Domain information includes information about the data type and default
formatting of the fields. The fields can be table fields, or calculated fields, which are determined by the print
logic in the application.
You can define a sort mode on input fields.
This table shows the sort modes you can select:
Description
Sort mode
The report sorts the printed records in ascending order.
Ascending
The report sorts the printed records in descending order.
Descending
The application is responsible for the order of the records that are printed. The report
does not sort the records.
Presorted
If no sort order is defined for an input field, the original order of the records is preserved. In that case, you
cannot link Before Field or After Field layouts to the input field.
Additional input fields are customer defined fields, and fields that are added by the report extension.

## Report script

Some behavior of a report cannot be modeled with the available properties on layouts or fields. Instead, a
report can have a script attached, which contains sections that are called when specific layouts are printed.
In the Report Designer, you cannot modify or add a script. If a personalization is present, then the standard
report script is still executed when appropriate. The standard report script can, for example, perform these
actions:
•
Calculate values
•
Skip to a specific line on the page for a layout
•
Repeat a layout multiple times

## Report personalization

The combination of changes to the report made in the Report Designer is stored as a personalization. You
can find these changes in the Report Personalizations (ttadv9507m000) session. As with other
personalizations, you can copy them to the role and company levels. When you print a report, the most specific
personalization is used.
The personalization does not replace the standard report. Only the changed or added layouts are stored in
the personalization. The standard report is still executed, and its logic. Layouts that are present in the
personalization are not executed by the standard.
