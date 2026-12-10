# General tasks

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

## Opening a report to personalize

Because of the close relationship between input data and the result, the Report Designer uses a printed
report as input. The Report Designer starts only if the report is printed to PDF through a device of type Display.
In the WebUI Print Settings (ttaad3108m000) session, you can configure the preview device to print to PDF.
1
Start a session and click the gears icon to open the settings menu.
2
On the settings menu, select Personalization > Personalize Reports. This message is displayed: Print
a report to start personalizing
Note:  The Personalize Report command is available in all sessions.
3
In the message window, click OK.
4
Print the report which to personalize. The report is displayed and the Report Designer starts in parallel.
After the Report Designer is triggered, see step 2, every report that is started is automatically opened in
the Report Designer.
Some processes print multiple reports at once. All these reports are displayed in the same Report Designer
instance. Any reports that are printed while the Report Designer is open are also displayed in that instance.
After the Report Designer is closed, you must run the Personalize Reports command again before you can
start a new Report Designer instance.
The main designer panel of the Report Designer initially shows the design of the layouts that are printed. At
this point the fields reflect the actual data on the report. Multiple side panels are available.

### Report Designer side panels

This table shows the side panels that are available in the Report Designer:
Description
Tab
Side panel
Contains a drop-down with the list of reports that were printed, and
lists all layouts in the selected report.
Below the drop-down, the current level of the printed personalization
is displayed. The personalization can be on user, role, or company
level. The personalization is always saved on user level.
Layouts
Report objects
Lists all report input fields. Table fields are grouped together. Non-table
fields are grouped as Calculated fields.
Input Fields
Lists items that can be added to the report layouts, but which are not
input fields. For example, lines, images, and barcodes.
Special Items
A context-sensitive area that shows various properties that are appli-
cable to the currently selected item or items.
Properties
Object Proper-
ties
A free text area that shows the comments which are added by the de-
signer related to the current selected object.
Comments
Lists warnings and errors. You must resolve the errors before you can
use the report personalization for printing.
This panel is collapsed by default. To view the list, click the up arrow
button in the lower-right corner of the page, or drag the panel up.
Problems

## Changing Report Designer settings

1
Click the gear icon in the main toolbar to open the Settings menu.
2
Change the desired settings.
See Report Designer settings on page 12.
3
Save the settings: on the Settings menu, select Save Layout.

## Report Designer settings

You can use the Settings menu to change Report Designer settings. This table shows the options on the
Settings menu:
Description
Option
Initially the Report Designer shows the field values as they were displayed on the
report. Select this option to show the field names (print expression) instead. This is
useful if, for example, several fields have the same content, or fields are empty.
Show Field Name
Description
Option
Select this option to switch back to the initial setting, so that field values are displayed
instead of field names.
Show Field Data
Use this sub-menu to change the size of the grid and text in the editor. This does not
affect the report. This can make text easier to read, or give a better overview of the
report layouts.
Grid Size
Use this option to toggle the visibility of the rulers in the editor. The rulers indicate
the size of the report layouts and the current position of the cursor.
Show Rulers
Use this option to toggle the grid visibility. This does not change the grid-based
editing behavior of the editor.
Show Grid
Select this option to make the grid visible on the actual report when the preview
option is used. This option can be useful to properly position and resize fields.
Show Grid During
Preview
Use this submenu to change the units that are displayed in the Report Designer. This
applies to the rulers, and the properties that are specified as a length.
Unit
Starts the Report Personalization - History (ttadv9508m000) session.
Report Personaliza-
tion History
Select this option to save the settings.
The options on the Settings menu and the panel sizes are remembered as part of
the workbench settings. These are also saved when you click Save changes and
exit in the main toolbar.
Save Layout
Select this option to reset all options to their default setting.
Reset Layout
Starts a dialog box with version information.
About

## Previewing the current report personalization

To re-run the report with the same data as was printed originally, click Preview in the main toolbar. When
you made changes, the new version of the personalization is used for the preview. If unsaved changes are
present, then you are prompted to save. You must save the personalization to make it effective. If you preview
the report without saving, then the previous version is displayed.
Note:  On certain reports the preview cannot give an identical result as the original printed report. We
recommend that you test the final personalization by printing from the session directly, instead of using the
preview option. The report can behave differently depending on the selected data. This is due to print
conditions or due to grouping, for example multiple orders with multiple lines. You can re-print the same
report from the session for another selection. Then the Report Designer uses that data for the preview option.

## Selecting a report, a layout, or fields

Initially the report is selected, and the Properties panel shows the report properties. To select the report
when something else is selected, click the editor area, outside of a layout.
You can work with fields in these ways:
•
Click a field, to select it.
•
To add a field to the current selection, hold down Ctrl and click the additional field.
•
To remove a field from the selection, hold down Ctrl and click that field.
•
When a field is selected, hold down Shift and click inside a layout. This expands the selection to include
all fields within the virtual box drawn from the selected field and the mouse pointer.
•
To select all fields in a selected layout, click SELECT ALL in the Properties panel header of the layout.
To select a layout, click its name in the Layouts panel. Alternatively, click an empty area inside the layout in
the main designer panel. To select multiple layouts, hold down Ctrl and click the additional layout.

## Removing personalizations

To remove personalizations for a single layout, on the toolbar in the Layouts panel, select Actions > Remove
personalizations for the selected layout.
The selected layout, including its fields and properties, are replaced with the layout from the standard report.
To remove personalizations for the entire report, on the main toolbar, select Actions > Remove All
Personalizations.
This action is equivalent to removing the record in the Report Personalizations (ttadv9507m000) session.
The Report Designer replaces all layouts, fields, and properties with those of the standard report.
