# Exporting to Excel

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

You can export a personalized report to an Excel workbook.
Prerequisites
Before you can export the report to Excel, these prerequisites must be met:
•
A "Rewrite File" device that uses the excelRD argument must be available.
See Creating an ExcelRD device on page 51.
•
The report must contain personalizations.
•
Excel Output properties must be specified in the report.
See Specifying Excel output properties on page 52.

## Creating an ExcelRD device

1
Start the Device Data (ttaad3500m000) session and click New.
2
Specify this information:
Device
Specify the device code. For example, EXCEL_RD.
Description
Specify a description.
Device Type
Specify Rewrite file.
Locale
Leave blank.
Intermediate File in XML Format
Select this check box.
Driver
Leave blank.
Shell Command
Leave blank.
4GL Program
Leave blank.
Argument
Specify excelRD.
Path
Specify the path to store the output file.
Change Output file allowed
Select this check box.
Page Length
Specify 0.
See the online help of the Device Data (ttaad3100s000) session.
3
Click Save.

## Specifying Excel output properties

You must specify various Excel output properties in the report.
1
For the report as a whole, specify the Sheet Name property.
See Changing report properties on page 15.
2
For the layouts in the report, specify the Rows property.
For Before Field layouts, you must also specify the Sheet Break property, and optionally, the Sheet
Name Expression property.
See Changing layout properties on page 20.
3
For fields, images, labels, and barcodes, specify the Excel Output Column and Excel Output Row
properties.
Note:  When printing to an EXCELRD device, only fields, images, labels, and barcodes for which these
properties are filled are included in the Excel workbook. A property is ‘filled’ if the property is not blank
and not equal to zero.
See these sections:
•
Changing field properties on page 23
•
Image on page 28
•
Label on page 30
•
Barcode on page 34
If you select multiple items, you can simultaneously specify property values for the selected items:
•
If you specify a column, the specified value is applied to the first selected item, and is incremented
for the other selected items. For example, you have selected four items and you specify B in the
Column property. For the first selected item, the value of the Column property is B. For the other
three items, the value of the Column property is C, D, and E respectively.
•
If you specify a row number, that number is applied to all selected items, so that these items have
the same row number.

## Exporting a personalized report to Excel

1
Start the print session to which the personalized report belongs.
2
Specify the desired options and select the ExcelRD device.
You can select this device on the File tab in the Select Device (ttstpsplopen) session.
3
Print the report to the ExcelRD device.
a
Click Continue in the Select Device (ttstpsplopen) session. A Download File dialog box is displayed.
b
Click Download to store the generated spreadsheet on your computer.

## Example

This screenshot shows an example of a Purchase Order report (tdpur4401m000), for which a few report
elements are exported to an Excel workbook:
A green box refers to a report layout.
The blue text contains the Excel Output - Column and Excel Output - Row for the exported report element.
The Excel Output - Rows properties are decreased to avoid unnecessary empty lines, or increased to provide
enough space for the barcode.
Note:  You cannot mix up elements between report layouts. For example, you cannot move a header layout
element to a detail or any other layout.
