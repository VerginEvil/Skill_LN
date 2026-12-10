# Personalizing reports - basics

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

Use the Report Designer to make changes to the design of a 4GL application report, without modifying the
standard report or using an external reporting solution. The changes are stored as personalizations.

## Reports

Basic manipulations which are possible on report level.

### Changing report properties

1
Select the report to view.
2
Edit the report’s properties in the Properties panel.
These properties are available:
Columns
Specify the number of columns, in characters, that is available on the report. Specify a value between
1 and 255. By default, the PDF converter switches to landscape pages at a width of 150 columns.
This property is not available if you use exact positioning.
Paper Size
Select one of the predefined paper sizes, or select Custom Size to manually specify the width and height
of the paper.
Width
The width of the paper to use for this document. You can only change this value if Custom Size is selected
for the paper size.
Height
The height of the paper to use for this document. You can only change this value if Custom Size is selected
for the paper size.
Left Margin
Specify the left margin in mm or inches.
For details on margin settings, see Report Margin properties on page 18.
Right Margin
Specify the right margin in mm or inches.
Top Margin
Specify the top margin in mm or inches.
Bottom Margin
Specify the bottom margin in mm or inches.
Footer Margin
Specify the number of lines that are reserved for the footer layouts on a page. If the value is -1, then this
property is automatically determined by the reporting engine. If you have footer layouts of differing
heights and conditions, then you must specify this property, because the automatic calculation does
not work.
By default, footers are automatically positioned at the bottom of the page.
See Fixed positions for layouts on page 45.
This property is not available if the report uses exact positioning.
Page Length
Specify the number of lines to be printed on a page. If this value is -1, then the number of lines per page
depends on the chosen device.
This property is not available if the report uses exact positioning.
Footer Height per Page
If this check box is selected, the required footer space is calculated separately for each page. As a result,
space on each page is reserved only for the footers that are actually printed on that page. Report pages
do not print unnecessary blank lines, allowing more detailed lines to be printed per page.
If this check box is cleared, the reserved footer height per page is always the layout height of the highest
footer layout definition.
Grid columns have fixed width
If a font size is specified for a field, then it may be that the field content does not fit in the reserved area.
Normally the PDF converter then resizes columns to ensure that fields do not overlap and are positioned
in the correct relative order.
If this check box is selected, then the converter does not resize columns, but only draws the text. This
makes the layout more predictable when the font size is changed, at the risk of overlapping fields.
This property is not available if the report uses exact positioning.
Reset page number before layouts
Select the layouts for which the page number of the report should be reset. Whenever one of the selected
layouts is printed, the page number continues counting at 1. Only layouts for which the New Page
property is selected are available in the drop-down list.
Font
Specify the font to use for the report. You can override this setting for specific fields. The list of fonts is
automatically initialized using the system fonts, but additional fonts can be added manually. See the
Fonts (ttaad3560m000) session.
Note:  To print banking checks, these magnetic ink character recognition (MICR) fonts are available in
a cloud environment:
•
CCodeMICR: includes multiple MICR E13B fonts based on the MICR E13-B industry standard.
•
CCodeCMC7: includes multiple MICR CMC-7 fonts based on the MICR CMC-7 industry standard.
For more information about the MICR fonts, see the BarcodeResource website.
Color
Specify the font color for the report. You can override this setting for specific fields.
Font Size
Specify the font size, in points, for the report. You can override this setting for specific fields.
Background Image
Specify the image to be displayed as background for each page of the report.
Preserve Ratio
If this check box is selected, the background image is resized to fit the page. The original aspect ratio of
the image is maintained.
If this check box is cleared, then the image is stretched to fill the entire page.
Conditional Formatting
The indicator shows if a conditional format is present for this report object. Click the link to got to the
Conditional Formatting page.
See Applying conditional formatting on page 42.
Sheet Name
This property is relevant if you export the report to an Excel workbook.
Specify the name of the Excel workbook sheet to which the report must be exported. If you leave this
field blank, then the sheet name is Data.
See Exporting to Excel on page 51.

### Overrule report properties (Optional)

Several properties of a report or parts of a report can also be set in the PDF Properties (ttadv3138m100)
session.
This can affect and overrule the settings in the Report Designer. To avoid this, select the Overrule report
specific PDF properties by Report Designer check box in the Report Parameters (ttadv3141m000) session.
In this way you place the Report Designer in full control from a single point of setup.
PDF Properties
If PDF output is generated, the output layout can be affected by the information that is specified in the PDF
Properties (ttadv3138m100) session.
In this session you can set several properties including report margins, colors, page properties and specific
barcode properties.
These PDF properties are linked to one of these PDF property categories:
•
Global properties
These values are applied for each report, standard or personalized.
•
Report specific properties
These values are applied for a specific report code.
The properties can be overruled in these ways:
•
Values of global properties overrule the values of the corresponding default values in standard- or
personalized reports.
•
Values of report specific properties overrule values of each, corresponding, report property.
These properties are applied in printing standard reports and printing personalized reports.
For more details, see the session help.
Caution:  Changing the values of these properties can influence the report output layout immediately!
Report Parameters
This parameter is only valid for printing to PDF.
In the Report Parameters (ttad3141m000) session you can select or clear the Overrule report specific PDF
Properties by Report Designer check box.
The check box is cleared by default. The values of the properties from the PDF Properties (ttadv3138m100)
session are taken into account.
If this check box is selected, then the property values of the personalized reports are leading. Regardless of
the properties that are set as report specific in the PDF Properties (ttadv3138m100) session.
Caution:  Changing this parameter can affect the report output layout immediately!

### Report Margin properties

When the report uses columns and lines mode, the report left-, right-, top- and bottom margins, lie outside
the grid. A larger left or right margin, with all other properties equal, results in a narrower grid.
When the report uses exact positioning a larger left margin results in shifted layouts, labels, fields, and so on.
This is because the layouts have a relative left position from the left margin. The labels, fields and so on have
a relative left position to the top left corner of their respective layouts. In this case, the fields in the most right
position of the layout can move outside of the layout. They are moved into the margin at the right side of the
page. When that happens, you cannot save the design in the Report Designer and errors are shown in the
Problems Panel. The solution is to move the applicable fields back into the layout.
These situations can occur:
1
The PDF properties (ttadv3138m100) session contains report specific margin property values.
The Overrule report specific PDF properties by Report Designer check box in the Report Parameters
(ttadv3141m000) session is not selected.
Result: The report specific margin value from the PDF properties (ttadv3138m100) session is shown
and is not editable. The lock button next to the margin property is not shown.
2
The PDF properties (ttadv3138m100) session contains report specific margin property values.
The Overrule report specific PDF properties by Report Designer check box in the Report Parameters
(ttadv3141m000) session is selected.
Result: The report specific margin value from the PDF properties (ttadv3138m100) session is shown
and is editable. The lock button next to the margin property is shown in an open state.
3
The PDF properties (ttadv3138m100) session has global, not report specific, margin property value
defined.
Result: The global, not report specific, margin value from the PDF properties (ttadv3138m100) session
is shown and is editable. The lock button next to the margin property is shown in a open state.
The Overrule report specific PDF properties by Report Designer check box in the Report Parameters
(ttadv3141m000) session is not relevant.
4
The system default value for left- and right margins is used and is by default set to 20 mm.
The system defaults for top- and bottom margins are calculated, with regards to paper size, page length
and font.
Result: The default margin value is shown and is editable. The lock button next to the margin property
is shown in a open state.
The Overrule report specific PDF properties by Report Designer check box in the Report Parameters
(ttadv3141m000) session is not relevant.
Note:  For new report personalizations a tool tip of the margin property fields explains where the property
value comes from. This tool tip is always available in case the lock button next to the margin property is in a
locked state.
Warning:
Changing the Overrule report specific PDF properties by Report Designer check box in the Report
Parameters (ttadv3141m000) session can have immediately effect on printing reports. This applies mainly
for reports that have personalizations and report specific entries in the PDF properties (ttadv3138m100)
session. The report properties, such as margins, from the personalization are leading from that moment, and
entries in the PDF properties (ttadv3138m100) session are overruled. We recommend that you verify that
the report property values are equal to the report specific entries in the PDF properties (ttadv3138m100)
session for consistency.

## Layouts

Basic manipulations which are possible on layout level within a report.

### Changing layout properties

1
Select a layout. The layout’s properties are displayed in the Properties panel.
2
Edit the layout’s properties in the Properties panel. The size of the layout can also be changed by dragging
the handles at its edges.
These properties are available:
Columns
Specify the width of the layout as a number of characters. This may influence the dynamic sizing behavior
of the PDF converter for some standard reports. To observe this behavior, select Show grid during
preview on the settings menu.
This property is not available if the report uses exact positioning.
Lines / Height
If the report does not use exact positioning, the name of the property is Lines. Specify the height, in
lines, of the layout. This is the number of lines consumed on the page by the layout, regardless of its
content or the Extra lines property.
If the report uses exact positioning, the name of the property is Height. It has the same function as Lines,
but is specified as a length.
Extra lines / Extra Required Space
If the report does not use exact positioning, the name of the property is Extra lines. Before printing a
layout, the reporting engine determines the free space at the current page. If the layout does not fit on
the same page, the layout is printed on a new page. If the value of this option is 0, only the height of the
layout itself is taken into account. With this option you can increase the number of extra free lines for
the layout. You can use this property to ensure at least one detail line is printed together with the group
header.
If the report uses exact positioning, the name of the property is Extra Required Space. It has the same
function as Extra lines, but is specified as a length.
The Extra lines / Extra Required Space property is not available on Header and Footer layouts.
In the Development Tools and LN Studio this property is referred to as Extra Need.
Start on new page
If this check box is selected, the layout is printed on a new page. When a new page is started, also Header,
Footer, and Before Field layouts are printed. If the current line is at the top of the page, this option has
no effect.
If this property is set on a Before Field layout with a sequence number higher than another Before Field
layout, only the layout with higher sequence is printed on the new page. The other layout is printed on
the previous page and is not repeated on the new page. In this case, headers are printed on the new
page.
This property is not available on Header and Footer layouts.
Dataset
You can use this property to link the report layout to a dataset, which must be available in the
corresponding report extension. See Using Datasets on page 43..
Dataset Part
This property specifies at which time this dataset layout should be printed.
This property is only available if a dataset is selected.
See Using Datasets on page 43.
Datasets to Print
Specifies the link to a dataset to be printed whenever this layout is printed.
See Using Datasets on page 43.
Background Image
Specify the image to be displayed as background when this layout is printed.
Preserve Ratio
If this check box is selected, the background image is resized to fit the layout. The original aspect ratio
of the image is maintained.
If this check box is cleared, the image is stretched to fill the entire layout.
Conditional Formatting
The indicator shows if a conditional format is present for this report object. Click the link to got to the
Conditional Formatting page.
See Applying conditional formatting on page 42.
Standard print condition
This property is read-only. It shows the condition that must be true for the layout to be printed. The
expression is 3GL code.
Personalized print condition
Optionally, specify a condition to be used in addition to the standard condition.
You can use this property for these purposes:
•
Suppress the layout in some situations. The layout is printed only if both the standard condition
and the personalized condition are true.
•
Based on the value of report input fields, print a layout with a different style or a different selection
of fields.
•
Completely suppress a layout. To achieve this, specify 0 or false in this property.
Sheet Break
This property is relevant if you export the report to an Excel workbook and is only applicable for Before
Field layouts.
If this check box is selected, an Excel workbook sheet break occurs each time the Before Field Layout is
printed.
Sheet Name Expression
This property is relevant if you export the report to an Excel workbook and is only applicable if the Sheet
Break check box is selected.
Specify a name for the Excel workbook sheet, which can be any report input field, a plain text, or a
combination of both using ampersands (&).
If no sheet name expression is specified, the sheet name of the report is used. See Changing report
properties on page 15.
Rows
This property is relevant if you export the report to an Excel workbook.
Specify the number of Excel rows that is required for the layout.
For ‘non-exact positioned’ reports, the default value for this property is automatically set to the number
of lines in the layout.
Note:  For complex reports, the print condition alone does not guarantee that the report layout is printed if
the condition matches. The standard report might have a script with a complex programmed condition that
is invisible to the Report Designer.

### Adding a new report layout

1
Select an existing layout or a category in the Layouts panel.
2
Click the New icon on the toolbar in the Layouts panel.
The new layout is inserted after the selected layout. If a category was selected, the new layout becomes
the first layout in that category.
Sequence numbers in names of new report layouts
The name of a new report layout contains these two sequence numbers:
•
The first number is the sequence number of the selected layout, or 0 if a category was selected.
•
The second number is a sub-sequence number.
This does not mean that these layouts have a relation. They are completely independent and can also be
printed independently. The sequence numbers ensure the layouts are printed in the correct order, and new
layouts can be inserted even if there is no gap in the standard sequence numbers.
For example: The standard report has layout “Detail 1” and “Detail 2”. If you select the first detail layout and
then add a new layout, “Detail 1 1” is created. You can print this layout if “Detail 1” is not printed, and vice-versa.
The layouts are always processed in that order. If the “Detail 1” layout is removed, “Detail 1 1” is still processed
before “Detail 2”.
If a Before Field or After Field layout is added, you must link these layouts to a sorted report input field. If a
new layout is inserted after an existing layout, the new layout is linked to the same field. When adding a layout
for a different field, you can select that field on the menu that is displayed when you click the New icon.

### Deleting a report layout

1
Select the layout to remove.
2
Click the Delete icon on the toolbar in the Layouts panel.
This option is available only for layouts that were added in the personalization. Standard report layouts
cannot be removed.
Note:  Removing a layout is permanent. After the Report Designer has been closed, you cannot recover a
layout that was removed. Therefore, do not remove layouts that you may require again later. Instead of
removing a layout, you can suppress it through the Print Condition property.

## Fields

Basic manipulations which are possible on field level within report layouts.

### Changing field properties

1
Select a field. The field’s properties are displayed in the Properties panel.
When a single field is selected, the editor shows layout handles in the middle of each edge. You can
change the display size of the field through these handles and through the Properties panel.
2
Edit the field’s properties in the Properties panel.
These properties are available:
Print expression
Specify the content to print in this field. You can specify a field name, or a more complex 3GL expression.
Left
Specify the position of the field from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the field from the top of the layout.
This property is only available if the report uses exact positioning.
Width
Specify the reserved width of the field, in columns.
If the report uses exact positioning, this property is specified as a physical length.
Height
Specify the reserved height of the field.
If the report uses exact positioning, this property is specified as a physical length.
Domain
Specify the domain of the field. The domain specifies the data type and formatting defaults of the print
expression.
This property is read-only if the print expression is a report input field. In that case, the domain of the
field is used.
Show as Icon
If this check box is selected, an icon, instead of a description, is displayed for enumerate options. These
icons can be specified in the Enum Domain Formatting (ttgfd4525m000) session. If an icon is missing,
a default is used.
This option is available if the data type of the domain is Enumerated.
Linked with Domain
If this check box is selected, various formatting options are derived from the information on the domain.
If this check box is cleared, you can specify these options manually.
Data length
Specify the maximum number of characters for the field content. This property is only available if the
data type of the domain is String, Text, or Enumerated.
Display format
This property specifies the exact formatting of the field content. The format must be valid for either the
edit$ or the sprintf$ 3GL function.
This property is not available if the data type of the domain is String, Text, or Enumerated.
Alignment
Specify the horizontal alignment of the field content within its reserved space.
If the report uses exact positioning, you can also specify vertical alignment.
This property is not available if the data type of the domain is Text, Date, or Date-Time (UTC date).
Wrap Data
If this check box is selected, data of the field is wrapped if it does not fit within the specified Width
property.
This property is only available if the report uses exact positioning.
This property is not available for enumerated fields for which the Show as Icon property is set.
Minimum lines
Specify the minimum number of lines to print for:
•
Text fields
•
Data fields for which the Wrap Data property is set
Maximum lines
Specify the maximum number of lines to print for:
•
Text fields. If this value is 0, the entire text is printed.
•
Data fields for which the Wrap Data property is set. This value must be greater than or equal to the
value of the Minimum lines property.
In footer layouts, this property is not available.
Line spacing
Specify the line-spacing as a factor of the font size.
This property is only available if the report uses exact positioning.
In a report that uses exact positioning, you cannot directly change the height of text fields, or data fields
for which the Wrap Data property is set. Instead, the visual height in the Report Designer is determined
by the Minimum lines property. The height of a single line is determined by the Line spacing and Font
Size properties.
Language Expression
Specify the language in which to print the field content, or for which language the date format should
be retrieved.
This property is available only if the data type of the domain is Date, Date-Time (UTC date), Text, or
Enumerated.
Currency Expression
Specify the currency for which to retrieve the generic formatting.
This property is available only if the data type of the domain is Float or Double.
Aggregation Function
If set, the print expression is aggregated using the selected function, and the aggregated value is printed
instead.
Depending on the layout type in which the field is present, different records are aggregated. For an
aggregated field in a Footer layout, the records that are printed on that page are aggregated. For an
aggregated field in an After Field layout, all records for which the corresponding field has the same value
(the sort group) are aggregated.
This table shows the available aggregation functions:
Description
Function
The number of records. The print expression is unused for this function.
Count
The sum of the grouped values. This value is reset for each group.
Total
The sum of the values across groups.
Cumulative
The minimum value within the group.
Minimum
The maximum value within the group.
Maximum
The average of the grouped values.
Average
This option is available only if the data type of the domain is a numeric type.
Aggregation Condition
You can use this property to filter the records for which the value should be aggregated. If the 3GL
expression evaluates to False, the value of the current record is not considered for the aggregated value.
This option is only available if an aggregation function is selected.
Calculate in layout
Optionally, select one or more layouts. The value is aggregated only if the selected layouts are printed.
If the session sends data to the report, but none of the selected layouts are printed, the value remains
equal.
This option is only available if the Aggregation function is set to Cumulative.
Reset after layout
Optionally, select one or more layouts. The value and suppression of the aggregate are reset if the
selected layouts are printed. This is useful if a single report contains multiple documents.
This option is only available if one or more layouts are selected for the Calculate in layout option.
Suppress after layout
Optionally, select one or more layouts. The printing of the aggregated value stops after any of the selected
layouts are printed.
This is useful if a total amount is printed in a layout that is displayed before the aggregate. This situation
occurs, for example, if the aggregate is in a footer layout.
This option is only available if one or more layouts are selected for the Calculate in layout option.
Suppression variable
Normally a variable name is automatically generated if one or more layouts are selected for the Suppress
after layout option. You can use this option to override that name with a specific variable name. This
variable is declared by the Report Designer and should not be an input field of the report.
You can use this option to suppress other fields, or the entire layout, instead of only the aggregate.
This option is only available if one or more layouts are selected for the Suppress after layout option.
Suppress Identical Values
If this check box is selected, a repeated value in this field is printed only once. Whenever the value of the
field changes, it is printed again.
Unless this field changes
Ignores the suppression of identical values whenever the selected field changes. Through this property
you can print the first value for each group, even if it is identical to the last value of the previous group.
This option is only available if Suppress Identical Values is selected, and the report has sorted input
fields.
Formatting
You can format the field as bold, italic, and underlined.
Color
Specify the text color of the field contents.
Background
Specify the background color of the field. This fills the entire reserved space, regardless of the length of
the field contents.
Font
Specify the font of the field. See the Fonts (ttaad3560m000) session. If not specified, the font that is
specified on the report is used. This value is displayed below the font property.
Font Size
Specify the font size of the field, in points. If not specified, the font size that is specified on the report is
used. If that value is specified, it is displayed below the property. If no value is specified on the report,
the PDF converter automatically resizes the text to fit the field. A calculation of that size is displayed
below the property.
Border
Specify which sides of the field should have a border and specify the border thickness, style, and color.
Print condition
Specify the condition that must be met for the field to be printed. The expression is 3GL code.
Column
This property is relevant if you export the report to an Excel workbook.
Specify the Excel column on the current sheet where the field should be placed.
If you select multiple items, the specified value is applied to the first selected item. The value is
incremented for the other selected items. For example, you have selected four items and you specify B
in the Column property. For the first selected item, the value of the Column property is B. For the other
three items, the value of the Column property is C, D, and E respectively.
If you leave this property blank, the field is not included in the workbook.
Row
This property is relevant if you export the report to an Excel workbook.
Specify the Excel row number where the field should be placed. The value cannot be greater than the
value of the Rows property of the layout in which the field is present.
If you select multiple items, the specified row number is applied to all selected items. Therefore, these
items have the same row number.
For ‘non-exact positioned’ reports, the default value for this property is automatically set to the layout
line number within the layout. You can edit this value.

### Adding a field

To add a new data field, drag the corresponding input field onto the target layout. The field uses the formatting
and alignment options of the domain that is linked to the report input field.
After adding the field, you can change the field properties in the same way as for existing fields.
The print expression is based on the report input field and its type. For array fields, the expression refers to
the first element.

### Adding a special field

Not all fields are input fields. The Special Items panel lists these non-input fields:
•
Image
•
Line
•
Label
•
Text
•
Predefined Field
•
Barcode
•
Box
•
Signature
These special fields have a default size and no value set, when applicable.
To add a special field to the layout:
1
Drag the special field from the Special Items panel to the desired position in the layout.
2
In the Properties panel, specify the properties for the special field.
Alternatively, you can add a label or text with the description of an input field. To do so, drag the icon
next to the input field to the desired position in the layout.
Image
After adding an image to a layout, you must choose one of these types:
Company Logo
The logo for the current company is retrieved from the Companies (ttaad1100m000) session. If no logo is
defined for the current company, the logo of company 0 is used.
Static Image
You can upload an image file in the Report Designer. The image is stored on the LN server.
Image Field
The image field of a table is retrieved. You can upload these images in various LN sessions, such as the
Business Partners (tccom4500m000) session.
This option is only available if a report input field of the correct type is available.
Image Path
Specify a report input field that contains the path to the image file on the LN server.
You can create a report extension to add the report input field and set its value to the desired path of the
image. Optionally, the report extension can also retrieve the image from an external source, such as IDM.
This option is available only if a report input field of the single-byte string type, with a length of at least 60
characters, is available.
When an image is specified, but its file cannot be found on the LN server, an error is reported when printing.
These properties are available:
Left
Specify the position of the field from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the field from the top of the layout.
This property is only available if the report uses exact positioning.
Width
Specify the width of the field, in columns.
If the report uses exact positioning, this property is specified as a length.
The image is automatically re-sized to fill the field. This does not change the aspect ratio of the image.
Height
Specify the height of the field, in lines.
If the report uses exact positioning, this property is specified as a length.
Alignment
Specify the horizontal and vertical alignment of the image within the field.
Column
This property is relevant if you export the report to an Excel workbook.
Specify the Excel column on the current sheet where the image should be placed.
If you select multiple items, the specified value is applied to the first selected item. The value is incremented
for the other selected items. For example, you have selected four items and you specify B in the Column
property. For the first selected item, the value of the Column property is B. For the other three items, the
value of the Column property is C, D, and E respectively.
If you leave this property blank, the image is not included in the workbook.
Row
This property is relevant if you export the report to an Excel workbook.
Specify the Excel row number where the image should be placed. The value cannot be greater than the value
of the Rows property of the layout in which the image is present.
If you select multiple items, the specified row number is applied to all selected items. Therefore, these items
have the same row number.
For ‘non-exact positioned’ reports, the default value for this property is automatically set to the layout line
number within the layout. You can edit this value.
Horizontal and vertical line
Both horizontal and vertical lines automatically expand their size to the maximum length that is possible at
the current position.
These properties are available:
Left
Specify the position of the line from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the line from the top of the layout.
This property is only available if the report uses exact positioning.
Width / Height
Specify the width or height of the line, in columns or lines.
If the report uses exact positioning, this property is specified as a length.
Left end / Right end
Specify the ending of a horizontal line, to connect corners to other lines.
This property is not available if the report uses exact positioning; lines can overlap instead.
Line thickness
Specify the thickness of the line as a length.
This property is only available if the report uses exact positioning.
Line style
Specify the style of the line: solid, dashed or dotted.
This property is only available if the report uses exact positioning.
Color
Specify the color of the line.
Label
You can use labels for fixed text that is language-dependent. When printing, the reporting engine automatically
selects the best fitting label in the current language.
These properties are available:
Label
Specify the label code to be printed. The label must be present in the package of the report, or in the
extensibility package.
You can also search labels by description. After you specify a part of the description in the field, the workbench
shows a list of matching labels. If only one label matches the description, that label is selected automatically.
Left
Specify the position of the field from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the field from the top of the layout.
This property is only available if the report uses exact positioning.
Width
Specify the reserved width of the field, in columns.
If the report uses exact positioning, this property is specified as a length.
Height
Specify the reserved height of the field. For multi-line labels, this must be a multiple of the number of lines.
If the report uses exact positioning, this property is specified as a length, and there is no relation to the
number of lines.
Data length
Specify the maximum number of characters for the label description.
Label lines
Specify the maximum number of lines for the label description.
Wrap Data
If this check box is selected, data of the label is wrapped if it does not fit within the specified Width.
This property is only available if the report uses exact positioning.
This property is only available for labels for which the Label lines property is set to 1.
Minimum lines
Specify the minimum number of lines to print for a label for which the Wrap Data property is set.
Maximum lines
Specify the maximum number of lines to print for a label for which the Wrap Data property is set. This value
must be greater than or equal to the value of the Minimum lines property.
In footer layouts, this property is not available.
Line spacing
Specify the line spacing as a factor of the font size.
This property is only available if the report uses exact positioning.
In a report that uses exact positioning, you cannot directly change the height of a label for which the Wrap
Data property is set. Instead, the visual height in the Report Designer is determined by the Minimum lines
property. The height of a single line is determined by the Line spacing and Font Size properties.
Align according to domain
If this check box is selected, the alignment of the label is linked to the alignment of the corresponding field.
This check box is available only if the label code is a table field.
Alignment
Specify the horizontal alignment of the label within its reserved space.
This option is not available if Align according to domain is selected.
If the report uses exact positioning, you can also specify vertical alignment.
Formatting
You can format the field as bold, italic, and underlined.
Color
Specify the text color of the label description.
Background
Specify the background color of the label. This fills the entire reserved space, regardless of the length of the
label description.
Font
Specify the font of the label. See the Fonts (ttaad3560m000) session. If not specified, the font that is specified
on the report is used. This value is displayed below the font property.
Font Size
Specify the font size of the label, in points. If not specified, the font size as specified on the report is used. If
that value is specified, it is displayed below the property. If no value is specified on the report, the PDF
converter automatically resizes the text to fit the field. A calculation of that size is displayed below the
property.
Border
Specify which sides of the label should have a border and specify the border thickness, style, and color.
Print Condition
Specify the condition that must be met for the label to be printed. The expression is 3GL code.
Column
This property is relevant if you export the report to an Excel workbook.
Specify the Excel column on the current sheet where the label should be placed.
If you select multiple items, the specified value is applied to the first selected item. The value is incremented
for the other selected items. For example, you have selected four items and you specify B in the Column
property. For the first selected item, the value of the Column property is B. For the other three items, the
value of the Column property is C, D, and E respectively.
If you leave this property blank, the label is not included in the workbook.
Row
This property is relevant if you export the report to an Excel workbook.
Specify the Excel row number where the label should be placed. The value cannot be greater than the value
of the Rows property of the layout in which the label is present.
If you select multiple items, the specified row number is applied to all selected items. Therefore, these items
have the same row number.
For ‘non-exact positioned’ reports, the default value for this property is automatically set to the layout line
number within the layout. You can edit this value.
Text
Use this special field to add fixed, language-independent, text to the report. It is commonly used for single
characters such as the plus sign or a colon.
These properties are available:
Text
Specify the text to be printed on the report.
Left
Specify the position of the field from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the field from the top of the layout.
This property is only available if the report uses exact positioning.
Width
Specify the reserved width for the field, in columns.
If the report uses exact positioning, this property is specified as a length.
Height
Specify the reserved height of the field, in lines.
If the report uses exact positioning, this property is specified as a length.
Alignment
Specify the horizontal alignment of the text within its reserved space.
If the report uses exact positioning, you can also specify vertical alignment.
Formatting
You can format the field as bold, italic, and underlined.
Color
Specify the text color of the text.
Background
Specify the background color of the field. This fills the entire reserved space.
Font
Specify the font face of the text. See the Fonts (ttaad3560m000) session. If not specified, the font specified
on the report is used. This value is displayed below the font property.
Font Size
Specify the font size of the text, in points. If not specified, the font size specified on the report is used. If that
value is specified, it is displayed below the property. If no value is specified on the report, the PDF converter
automatically resizes the text to fit the field. A calculation of that size is displayed below the property.
Border
Specify which sides of the text should have a border and specify the border thickness, style, and color.
Print Condition
Specify the condition that must be met for the text to be printed. The expression is 3GL code.
Predefined field
You can use several data fields on all reports, without having to define them as input fields. In the Development
Tools and LN Studio these are referred to as Specials.
These properties are available:
Special
Specify the type of predefined field to be printed.
This table shows the available types:
Description
Predefined field type
The description of the company in which the report is printed, as defined in
the Companies (ttaad1100m000) session.
Company Description
The number of the company in which the report is printed.
Company Number
The current date on which the report is printed.
Date
The current time on which the report is printed.
Time
The current number of records printed to the report.
Number of Records
The current page number.
Page
The total number of pages. This option is only supported when printing to
PDF.
Page Count
The description of the report.
Report Description
Left
Specify the position of the field from the left side of the layout.
This property is only available if the report uses exact positioning.
Top
Specify the position of the field from the top of the layout.
This property is only available if the report uses exact positioning.
Width
Specify the reserved width for the field, in columns.
If the report uses exact positioning, this property is specified as a length instead.
Height
Specify the reserved height of the field, in lines.
If the report uses exact positioning, this property is specified as a length instead.
Data Length
Specify the maximum length of the field content.
You can modify this property only for Company Description and Report Description.
Alignment
Specify the horizontal alignment of the text within its reserved space.
If the report uses exact positioning, you can also specify vertical alignment.
Formatting
You can format the field as bold, italic, and underlined.
Color
Specify the text color of the field.
Background
Specify the background color of the field. This fills the entire reserved space.
Font
Specify the font face of the field. See the Fonts (ttaad3560m000) session. If not specified, the font specified
on the report is used. This value is displayed below the font property.
Font Size
Specify the font size of the field, in points. If not specified, the font size specified on the report is used. If that
value is specified, it is displayed below the property. If no value is specified on the report, the PDF converter
automatically resizes the text to fit the field. A calculation of that size is displayed below the property.
Border
Specify which sides of the field should have a border and specify the border thickness, style, and color.
Barcode
You can add a barcode to a layout, and then choose the appropriate barcode type. The contents of the barcode
depend on the type, and can be specified as a 3GL expression. The available properties depend on the selected
barcode.
These properties are generic:
Barcode Type
Specify the barcode symbology to use; both 1D and 2D barcodes are supported.
Data Expression
Specify the 3GL expression that evaluates to the data to print in the barcode. The permitted contents depend
on the selected barcode type.
Handling of Spaces
Specify how spaces are handled in the barcode.
•
Trim
Leading spaces and trailing spaces are removed. This is the default value.
•
Shift left
Leading spaces are removed.
•
Strip
Trailing spaces are removed.
•
Remove all
All spaces are removed.
•
No
The literal value is used.
Width
Specify the reserved width of the barcode, in columns. To preserve legibility of the barcode, the PDF converter
does not always scale or truncate barcode contents to fit the fields. Use the Show grid during preview
option to observe this behavior.
Height
Specify the reserved height of the barcode.
Print Condition
Specify the condition that must be met for the barcode to be printed. The expression is 3GL code.
Column
This property is relevant if you export the report to an Excel workbook.
Specify the Excel column on the current sheet where the barcode should be placed.
If you select multiple items, the specified value is applied to the first selected item. The value is incremented
for the other selected items. For example, you have selected four items and you specify B in the Column
property. For the first selected item, the value of the Column property is B. For the other three items, the
value of the Column property is C, D, and E respectively.
If you leave this property blank, the barcode is not included in the workbook.
Row
This property is relevant if you export the report to an Excel workbook.
Specify the Excel row number where the barcode should be placed. The value cannot be greater than the
value of the Rows property of the layout in which the barcode is present.
If you select multiple items, the specified row number is applied to all selected items. Therefore, these items
have the same row number.
For ‘non-exact positioned’ reports, the default value for this property is automatically set to the layout line
number within the layout. You can edit this value.
Box
The box is a background item that does not contain any data. You can use a box to add a background color
on an area. The box can be positioned behind other fields.
These properties are available:
Left
Specify the position of the box from the left side of the layout. This property is only available if the report
uses exact positioning.
Top
Specify the position of the field from the top of the layout. This property is only available if the report uses
exact positioning.
Width
Specify the width of the box, in columns. If the report uses exact positioning, then this property is specified
as a length.
Height
Specify the height of the box, in lines. If the report uses exact positioning, then this property is specified as
a length.
Background
Specify the background color of the box.
Border
Specify which sides of the box should have a border and specify the border thickness, style, and color.
Print Condition
Specify the condition that must be met for the box to be printed. The expression is 3GL code.
Signature
You can use the signature to add a visual representation for a digital signature. The signature can be a
combination of an image and text. The printed document contains an empty field that is a placeholder for
the digital signature. When the document is signed using Document Output Management, the field is filled.
These properties are available:
Left
Specify the position of the signature from the left side of the layout. This property is only available if the
report uses exact positioning.
Top
Specify the position of the signature from the top of the layout. This property is only available if the report
uses exact positioning.
Width
Specify the width of the signature, in columns. If the report uses exact positioning, then this property is
specified as a length.
Note:
Occasionally, the signature text may appear smaller than expected, or this error message is displayed:
"Signing error: Unable to create a visual signature. The signature field box is too small!" To
resolve this issue:
•
Increase the size of the signature box in the report layout.
•
Adjust the report personalization settings accordingly.
To avoid display or error issues, make sure the signature's font size, font file, and text content fit within the
defined dimensions of the signature box.
Height
Specify the height of the signature, in lines. If the report uses exact positioning, then this property is specified
as a length.
Note:
Occasionally, the signature text may appear smaller than expected, or this error message is displayed:
"Signing error: Unable to create a visual signature. The signature field box is too small!" To
resolve this issue:
•
Increase the size of the signature box in the report layout.
•
Adjust the report personalization settings accordingly.
To avoid display or error issues, make sure the signature's font size, font file, and text content fit within the
defined dimensions of the signature box.
Company Logo
The logo for the current company is used as image for the signature. The logo is retrieved from the Companies
(ttaad1100m000) session.
Static Image
You can upload an image file in the Report Designer. The image is stored on the LN server.
Image Path
Specify a report input field that contains the path to the image file on the LN server.
You can create a report extension to add the report input field and set its value to the desired path of the
image. Optionally, the report extension can also retrieve the image from an external source.
The image must still exist when the document is signed and the signature is filled in.
This option is available only if a report input field of the single-byte string type, with a length of at least 60
characters, is available.
Image Position
Specify the position of the image when both an image and text are used for the signature.
Text
Specify the text to show in the signature.
This table shows the variables that you can specify in the text; the variables are replaced when the document
is signed:
Description
Variable
The common name of the certificate that is used to sign the document.
#signer#
Displays the signer's email address from either the Subject or the RFC822 field.
If the certificate includes an RFC822 email, it is shown in the digital signature.
#signerEmail#
The date at the moment of signing.
#date#
The time at the moment of signing.
#time#
Description
Variable
The content of the signature.text1 variable as configured in the report rule.
#signature.text1#
The content of the signature.text2 variable as configured in the report rule.
#signature.text2#
Horizontal alignment of text
Specify the horizontal alignment of the text within the signature.
Vertical alignment of text
Specify the position of the text relative to the image.
Font
Specify the font of the text.
Note:  Font styles, such as bold, italic, or underline cannot be applied to the signature. Instead, select a font
file that already includes the desired formatting. For example:
•
Use Roboto Bold to apply the Roboto font in bold.
•
Use Noto Sans Condensed Bold Italic to apply Noto Sans with bold and italic styles.
Font size
Specify the font size of the text in the signature, in points.
Color
Specify the text color for the signature.
Background
Specify the background color for the signature.

### Moving, copying, or deleting a field

To move a field or a group of fields, select the field or group and then drag it to a new position. You cannot
position fields on top of each other. You cannot move fields outside of their current layout, because often
there is an implicit data dependency. You can also move fields by using the keyboard. Hold down Ctrl and
use the arrow keys to move the selected fields. Press Shift at the same time to move the fields faster.
To copy fields a field or a group of fields, select the field or group and click Copy in the main toolbar, or press
Ctrl + C. You can copy fields within the current layout and to another layout. You can copy fields to the
clipboard by selecting Actions > Copy to Clipboard. To paste these fields, select Actions > Paste from
clipboard, or press Ctrl + V. Fields that are copied to the clipboard can also be pasted on other reports.
To delete fields, a field or a group of fields, select the field or group and click Delete in the main toolbar, or
press the Delete key.
