# New report creation

> Source: `Infor LN Report DesignerDevelopment Guide (Cloud andOn-premises) 202612.pdf`

## Generating new reports

1
Start the Generated Reports (ttadv3548m000) session. An overview of the generated reports and
sessions is displayed.
2
Click New. The Select Current Activity (tlprj0140m000) session starts.
Generating new reports is done through activity-based development. Therefore, an activity must be
selected or created. These are the same activities as used by LN Studio and extensibility.
You must have developer authorization for the extensibility package, ‘tx’.
Note:  Before you can select an activity, extensibility parameters must be present. See the Initialize
Extensibility (ttext0200m000) session and the  Infor LN Extensions Development Guide .
3
Select an activity and click OK. The Report Designer is started with a different layout and the Report
Configuration dialog box is displayed.
4
In the Report Configuration dialog box, specify these properties:
Report code
The package and module code is “txgre”. This is read-only. Specify the rest of the report code. By default,
the first free sequence number is displayed.
Report description
Specify the description of the report, in the current language of the user.
Size
The size specifies the default margins and number of columns for the report. These sizes are defined in
the Default Sizes (ttadv3540m000) session.
Session description
Specify the description of the session, in the current language of the user.
Main table
Specify the first table to be selected by the generated session. The main table determines the overall
structure and grouping on the report. After selecting a main table, you can select referred tables in both
directions.
5
Click OK.
These panels are displayed:
Tables
The tree of references. The Refers-to folder contains tables with details of the selected table. The
Referred-by folder contains tables that refer to the selected table.
For example: Sales Orders (tdsls400) refers to Sales Offices (tdsls012), which is one detail of the sales
order. Sales Orders (tdsls400) is referred by Sales Order Lines (tdsls401). The lines refer to the order.
From refers-to tables you can browse further to other refers-to tables only. For referred-by tables, both
directions are available.
Next to the header of the panel, a breadcrumb from the main table to the selected table is displayed.
Click a table in the breadcrumb, to select that table.
Fields
The list of fields of the currently selected table. Array fields are displayed multiple times, once for each
element. The Selected column indicates whether a field is currently selected for the report.
Selected Fields
The overview of currently selected fields, with the same structure as the report has. The main table is
always present as a group. Fields of that table and refers-to tables are displayed in the Fields list below
the table.
If fields of a referred-by table are selected, a new group is created for that table, and the fields are added
to that group. In the same way, fields of refers-to tables of the sub-group are displayed in that list.
For example, with Sales Orders as main table, all fields of the Sales Orders table and all fields of refers-to
tables of sales orders are displayed in the main group. If a field of Sales Order Lines is selected, a new
group is created. All fields of refers-to tables of sales order lines are displayed in that new group.
Properties
This panel shows the session and report description and code. The properties of the currently selected
group are also displayed.
When you open an existing record in the Generated Reports (ttadv3548m000) session, this view is directly
displayed, without showing the Report Configuration dialog box. In that case, you can open the Report
Configuration dialog box by clicking Report Configuration on the main toolbar.

### Adding or removing fields

You can add or remove fields to the current selection by toggling the Selected column in the Fields panel. If
the first field of a table is selected, a new group is added automatically. In the same way, if the last field is
de-selected, the group is removed automatically.
The selected fields indicate which fields are available on the report. If enough room is available, then they
are visible by default. Otherwise, they are added as report input field, but not placed on a layout.
Fields are added to the report in the order they are selected. In the Selected Fields panel, you can move fields
within a group, and groups within their parent group by dragging them to the desired position.

### Changing group properties

After selecting a table in the Tables panel or the Selected Fields panel, the corresponding group is displayed
in the Properties panel.
Field Direction
Specify the direction of the fields on the report layout. Horizontal means the fields are in a grid below their
labels. Vertical means the fields are positioned in a list next to their labels.
Filter Present
The checkmark indicates whether a filter is specified for this group. The hyperlink starts the Report Dataset
Filter (ttadv9140m000) session, in which you can define a filter.
Filter Text
If a filter is present, you can specify a textual description of the filter in this field. The specified text is displayed
in the generated session.
Print group if no subgroups are printed
By default, a group is printed, even if no data is present or if all data is filtered out of the set. If this check box
is cleared, such a group is suppressed.

### Applying a filter to a group

1
Click the Filter Present hyperlink in the Properties panel. The Report Dataset Filter (ttadv9140m000)
session starts.
2
Add records with these properties:
Catenation Operator
Specify how this record should be combined with the other records. The first record is always an “if”.
Other records can be “and”, or “or”:
•
“And” means the data must match both records.
•
“Or” means the data must match one of the records to be printed.
The conditions are grouped automatically. Each “and” starts a new group, and each “or” becomes part
of the previous group. This grouping is indicated by the parentheses in the session.
Field Name
Specify the field on which to apply the filter.
Condition Operator
Specify the way in which to compare the specified value with the field value.
Input
If this check box is selected, the user can specify a value for the filter in the generated session. Otherwise,
the value is always applied implicitly, and not displayed in the session.
Value
The value with which to compare the field value. If Input is enabled, then this becomes the default value
that is displayed in the session, but the user can change it.
Match Case
If this check box is selected, comparison of text fields is case-sensitive. Thus, for example, ”field content”
is treated differently from “Field content”.

### Generating the session and report

After selecting fields and optionally adding a filter, you can generate the session and report. You can click
Generate and run on the main toolbar to generate the session and report, and start the session afterwards.
In the generated session, you can print the report and test the filter. After closing the session, the Report
Designer does not switch to design mode. If no changes have been made since the last time the report was
generated, this button shows the text “Run” instead.
You can click Generate and design on the main toolbar to generate the session and report, and start the
session afterwards. In this case, if you print the report, after closing the session the Report Designer switches
to design mode for the generated report. You can style or position additional fields as appropriate. In the
design mode, a new button is available on the main toolbar to switch back to the generation mode. If no
changes have been made, this button shows the text “Design” instead.

## Modifying generated reports

1
Start the Generated Reports (ttadv3548m000) session. An overview of the generated reports and
sessions is displayed.
2
If not a current activity is selected before, select Actions > Select Current Activity.
See Generating new reports on page 55.
3
Select the generated report. Select Actions > Check-Out.
4
Click Report Designer.
5
In Report Designer you can perform these actions:
•
Add or remove fields.
•
Change group properties.
•
Apply a filter to a group.
•
Generate the session and report.
For the applicable steps for each action, see Generating new reports on page 55.
6
Select Actions > Check-In.
7
Accept the default revision text or specify your own text and click Save changes and exit. Before you
checked in the generated report, the new generated report or the new version of the generated report
was only available for you. After check-in, the most recent version of the generated report is available to
all users who set their activity context to your activity.
8
Select Actions > Commit.
The new generated report, or the new version of the generated report, is available to all users.

### Activity context

When starting the Generated Reports (ttadv3548m000) session, the activity context is automatically set to
your current activity. The activity context is changed when you select another current activity.
After the activity context is set, the sessions that are started run within this context. The sessions include the
functionality that is added in the generated reports.
With Options and Debug and Profile 4GL, you can also set activity context.
When the generated reports are committed, the sessions include the generated report functionality without
the requirement to set the activity context.
Activity in title of session tab
This section is only applicable if LN runs on-premises.
Hint: To ensure your session runs in the correct activity context, add the activity to the title that is used for
the session tab in LN UI. To achieve this:
1
Select Options > Settings and select your current profile.
2
Add –set BAAN_WIN_TITLE=”%S-%a to the Command field in your User Profile Details. The %a shows the
activity context. The result is, for example, Item Defaults-act0001.
