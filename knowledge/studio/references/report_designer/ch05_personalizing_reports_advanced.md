# Personalizing reports - advanced

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

The more advanced options in the Report Designer are discussed here.
Examples of these options are Conditional Formatting, running in the Exact Positioning mode, Report
Personalization Variants and several other advanced features of the Report Designer.

## Reports

Advanced manipulations which are possible on report level.

### Using multiple report personalization variants

Sometimes multiple designs are required for the same report. You can maintain such a personalization through
conditions on layouts or fields. If this becomes too complex, then you can use multiple variants instead. You
can use report personalization variants to create multiple personalizations on the same personalization level.
When printing a report for which multiple variants are applicable, the user can manually select the variant
to use.
Saving a new variant
You can use the Report Personalizations (ttadv9507m000) session to copy an existing personalization to
a new variant.
Alternatively, use this procedure to add a report personalization variant in the Report Designer:
1
Select Actions > Save as New Variant.
The Save Report Personalization as new variant (ttadv9207m000) session starts.
2
Specify the variant code.
3
Specify a label or a description.
4
Click OK to close the dialog and save the current personalization as a new variant.
The list of reports in the Layouts panel now shows a new entry for the same report, but with the variant
code you specified. You can modify and save the personalization in the same way as a normal report
personalization.
Determining applicable report personalizations
To determine which report personalization variants are applicable, only the most specific level for which a
personalization exists is considered. The most specific level is user, role, or company, in that order. If that
level contains multiple variants, then a choice is displayed. Otherwise the only available personalization is
used.
This table shows examples of personalizations, all for the same report:
Variant
For
Level
70
Company
Simplified Contract
SERVICE
Role
Complex Contract
SERVICE
Role
user1
User
If user1 prints the report, then the one personalization on user level is used; the user does not have to make
a choice.
If user2 with role SERVICE prints the report, then the two variants on role level are applicable; the user must
make a choice.
Alternatively, the extension can make the choice instead of the user. To do so, the Get Alternative Report
hook of the report extension should set the spool.report.variant predefined variable to the variant code to
print. In this case, the most specific level for which the variant exists is used: if user1 prints the report, and
the extension selects the “Simplified Contract” variant, then the personalization on role level is used.

### Using exact positioning

By default, a report personalization is based on the columns and lines mode. This mode has the limitation
that objects can only be defined on a specific column line combination.
You can convert the current personalization into the exact positioning mode. This conversion calculates the
correct position and size for each field, based on its current position and the grid definition of the report. To
return to the situation before the conversion, you must reinstate an earlier version through the Report
personalization History (ttadv9508m000) session.
After conversion, the report personalization is ignored when printing to devices without intermediate XML
file.
Reports may contain layout logic that is defined by the application. For example, jumping to the bottom of
the page when a certain layout is printed. A report with exact positioning overrules this layout logic. You can
define this logic in the Layout personalization.
See Fixed positions for layouts on page 45.
Converting a report to use exact positioning
Select Actions > Convert to Exact Positioning on the main toolbar. The editor is updated with the new report
definition and a different set of properties is available.
Zoom feature
The exact positioning mode has an accuracy of 0.1 mm or 0.01 inch in positioning fields or objects.
To provide better visibility in exact positioning mode, zoom in and zoom out functionality is available.
For reports that have been converted to exact positioning, the toolbar of the main designer panel contains
these zoom elements:
•
A zoom out (-) button
•
A text box that shows the current zoom level
•
A zoom in (+) button
You can re-size the main designer panel within a range of 20% - 500%.

### Text filters

Some LN reports support the concept of external and internal text in multiline text fields:
•
The external reports remove internal text, but do show external text.
•
The internal reports remove external text, but do show internal text.
In the Report Designer, you can perform these actions:
•
View the text filters that are defined in the standard report.
•
Define text filters for fields that do not have a filter.
Configuring text filters
1
Select a text field in a layout. A toolbar is displayed in the properties panel.
2
In the toolbar of the properties panel, click Text Filters to open a dialog box that shows all input fields
that have data type Text.
3
For the appropriate fields, select one of these options:
No Filter
This option indicates that currently no text filtering is applied. All lines are printed as is.
Show External Text
This option indicates that external text should be displayed:
•
For lines that start with ‘>’, the initial character is removed before printing.
•
Lines that start with ‘<’ are not printed.
•
Other lines are printed as is.
Show Internal Text
This option indicates that internal text should be displayed:
•
For lines that start with ‘<’, the initial character is removed before printing.
•
Lines that start with ‘>’ are not printed.
•
Other lines are printed as is.
Custom Filter
This option indicates that the text is filtered based on the settings for this text field in the Extension
Modeler.
For more information about custom text filtering in Infor LN, see the Infor LN Extensions Development
Guide.
Note:  If a text filter is defined in the standard report, these options are available:
External text:
•
Show External Text
•
Custom Filter & Show External Text
Internal text:
•
Show Internal Text
•
Custom Filter & Show Internal Text
The Custom Filter option can be combined with the Show External Text option or the Show Internal Text
option. If this is the case, the filter of the standard report script is processed after the custom filter is
processed.

### Applying conditional formatting

With conditional formatting you can change the formatting of fields based on data that is printed to the report.
In conditional formats, you can define these properties:
•
Foreground color
•
Background color
•
Bold
•
Italic
•
Underline
•
Border side
Top, Bottom, Left, Right, or combinations of these
•
Border style
•
Border thickness
•
Border color
If the report is in exact positioning mode, you can also set horizontal alignment and vertical alignment in a
conditional format.
You can specify conditional formats for these report elements:
•
Report
•
Layout
•
Label
•
Field
•
Special field
A single element can have multiple conditional formats. If multiple conditions evaluate to true, the formats
are merged. Conditional formats cannot be directly specified on all field types but a format on a report or
layout may also affect other field types.
Within a single element, properties are applied from top to bottom. For example, the first format of a field
specifies a blue background color. The second format specifies a red background color and white foreground
color. If both conditions are true, the field gets a blue background color and white foreground color.
Across elements, properties override properties on a higher level. For example, a conditional format on a
layout specifies a red background color and white foreground color. A conditional format on a field in that
layout specifies a blue background color. If both conditions are true, the field gets a blue background color
and white foreground color.
Specifying conditional formats
1
Select a report, layout, or field. In the Properties panel, a Conditional Formatting link is displayed.
2
Click this link to open the dialog box where conditional formats can be configured.
3
Add or remove conditional formats in the grid.
4
Use the arrow buttons to rearrange the formats. The properties that are available on the format have the
same meaning as the properties on the fields. The condition is 3GL code.

### Using Datasets

Data sets can be used to add extra information to personalize a report.
This property is only available if the report extension contains a dataset definition.
For more information about the types of extensibility in Infor LN, see the  Infor LN Extensions Development
Guide.
Select a report layout to specify the Dataset properties.. The layout’s properties are displayed in the Properties
panel.
Dataset
You can use this property to link the report layout to a dataset. The layout is not printed as part of the normal
flow, but only if the dataset is printed. This is controlled through the Datasets to Print property.
If a layout is linked to a dataset, it can only contain data fields that are specified by the dataset.
This property is read-only if the report layout contains data fields.
Dataset Part
This property specifies at which time this dataset layout should be printed. Select one of these values:
•
Header
This layout is printed once at the start of the dataset, and at the start of a new page.
•
Detail
This layout is printed for each record in the dataset.
•
Footer
This layout is printed once after all records in the dataset have been printed.
This property is only available if a dataset is selected.
Datasets to Print
Specify the datasets that should be printed whenever this layout is printed. A dataset is printed only if it has
any data.
This property is only available if the report extension contains a dataset definition, and the layout is not a
dataset layout.

## Layouts

Advanced manipulations which are possible on layout level within a report.

### Showing or hiding layouts

Initially the Report Designer shows only those layouts that were printed on the report for the selected data.
Use the check boxes in the Layouts panel for these purposes:
•
View and modify layouts that were not printed.
•
Show or hide specific layouts, or all layouts of a specific type.
Note:  These check boxes do not affect the report personalization. It is only a utility within the Report Designer,
but does not affect which layouts are printed on the report. To influence the report, you can use the Print
Condition property on the layout.
On the Actions menu, these commands to toggle layout visibility in the editor are available:
•
Show All
Makes all layouts of the report visible, regardless of whether they were printed.
•
Show only personalized layouts
Hides all unmodified layouts. Shows all layouts that were modified and all new layouts.
Note:  Personalized layouts are displayed with their names in italics, in both the Layouts panel and in the
editor. This does not apply to new layouts.

### Selecting multiple layouts

When multiple layouts are selected and the personalized print conditions differ, a single read-only Personalized
Print Conditions property field is shown in the Properties panel.
A message is displayed that several conditions are found and editing is not possible.
When the personalized print conditions are equal, the 'Personalized Print Conditions' field is shown as an
editable property field.
In the Properties panel of the multiple selected layouts, the property fields: Width/Height are acting the same
as for multiple selected fields.
A tool tip shows the "Maximum" and "Minimum" height of the selected layouts.

### Fixed positions for layouts

This option is only available if the report uses exact positioning. Except for footer layouts, layouts are printed
in sequence while they fit on the current page, exactly underneath the previous layout. Footers are stacked
on top of each other. The total height of the combined footers determines the reserved area.
You can change a layout to always print at a fixed position on the page. If the current page is beyond the fixed
position of a layout when the layout is printed, the layout is printed at the specified position on the next page.
If the layout is a footer layout, this does not happen: it is always printed at the specified position on the current
page. Multiple footer layouts can overlap each other.
Configuring fixed positions for layouts
1
Select a layout. A toolbar is displayed in the properties panel.
2
In the toolbar of the properties panel, click Layout Positions to open the dialog box.
3
For the selected layout, select one of these options:
No Fixed Position
This is the default option. The layout is printed on the position after the previous layout. For footer
layouts, this means the footer is printed above the next footer layout without fixed position, or at the
bottom of the page.
From Top
Specify a position. The layout is printed with the top of the layout at the specified position.
From Bottom
Specify a position. The layout is printed with the bottom line of the layout at the specified position.

## Fields

Advanced manipulations which are possible on field level within report layouts.

### Selecting multiple fields

You can make changes to multiple selected fields in one step.
1
To select a field, click it.
2
To select multiple fields, press Ctrl and click an additional field.
3
When multiple fields are selected, you can perform several changes:
Resize the fields in these ways:
•
Drag the left, right, top, and bottom anchors 'as one' based on the free space available for all fields.
The enlargement stops, vertically or horizontally, for all selected fields when one of the selected
fields cannot be enlarged further. For example because of a collision with another field or layout
boundary.
•
Specify the values of the left, right, top and bottom field borders in the properties panel.
4
Align the multiple selected fields with the left/right/top/bottom buttons in the top menu bar.
If this alignment action causes a collision with any other field or layout boundary, then the alignment
buttons are disabled.
5
In the Properties panel, you can specify this information:
•
The Left/Top/Width/Height value in the Exact Positioning-mode.
•
The Column/Line/Width/Height in the Matrix-mode.
The values are always editable and when the value is presented as 'empty', you can use the <+> & <->
buttons to perform the resizing functionality.
The tool tip shows the "Limited shared size" value. This is the maximal allowed value to specify in the
shared property fields for the selected fields.
Specify a "+" or "-" + <delta value> to add or subtract this delta value to its original value.
The "Limited shared delta" value, shows the maximal property delta value to specify for the selected
fields.
6
Specify for each selected field together these properties:
•
Data Alignment
•
Bold/Italic/Underscore
•
Colors
•
Font and Font Size
•
Excel Column/Row
7
Specify in the Borders property a border, the border thickness, style, and color.

### Wrapping data

If you use exact positioning for a personalized report and the Wrap Data property is set, data from data fields
and labels can be printed on multiple lines at runtime. For details about this Wrap Data property for fields
and labels, see these sections:
•
Changing field properties on page 23
•
Label on page 30
The Minimum lines property is used to reserve the space for these fields. The Maximum lines property allows
the number of lines to be expanded dynamically.
If the value of the Maximum lines property is equal to the value of the Minimum lines property, the layout
is printed unresized at runtime.
If the value of the Maximum lines property is greater than the value of the Minimum lines property, the
height of a layout can be increased. Consequently, all data that is below the top position of the label data to
be wrapped is shifted downwards.
Boxes that are placed around a field or label for which the Wrap Data property is set, are expanded vertically
at runtime. Consequently, the box height increases based on the number of lines the labels/fields expand.
This happens if the number of lines of data of the wrapped fields or labels is greater than the value of the
Minimum Lines property. The maximum number of expandable lines for these fields/labels in a box is set to
10 lines. So when the field expands by 12 lines, the box only expands by 10 lines.
Note:  If data does not fit within a label or data field, it is truncated to the available space taking into account
the width and maximum lines.
