# Application preferences

> Source: `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf`

Under Infor LN Studio Application in the preference pages, you can specify preferences related to application
development. To open the preference pages, in Eclipse, select Windows > Preferences.

## Preferences - BFlow

Use this dialog window to specify your BFlow preferences.
Clear console before launch
If this check box is selected, the LN Studio Console is cleared before a BFlow run or debug configuration is
launched.
Note:  In a multi-tenant environment you cannot run or debug BFlows with LN Studio. You can run BFlows
in the LN UI to see the result.
BFlow events log level
Select the global log level for BFlow events. Use this setting to control the type and amount of log events
received from the server that are displayed in the console.
To improve the performance when running BFlow cases that have many steps, select a log level that generates
fewer log messages.
This table shows, per log level, the log messages that are received.
Log Levels
Debug
Full
Medium
Minimal
Log Messages
✔
✔
✔
✔
ENVIRONMENT
✔
✔
✔
✔
STATE
✔
✔
✔
✔
NOTICE
✔
✔
✔
✔
WARNING
✔
✔
✔
✔
ERROR
✔
✔
✔
SESSION
✔
✔
CONNECTION
Log Levels
Debug
Full
Medium
Minimal
Log Messages
✔
✔
STEP
✔
✔
INFO

### Preferences - Templates

Use this dialog window to create, edit, and remove BFlow templates.
Overview window
Use the check boxes to enable and disable templates. If a check box is selected, you can select the
corresponding template when you create a BFlow step in the Create a New Infor LN Software Component
wizard.
Use these buttons to manipulate and configure templates:
Description
Button
Opens a dialog box to create a new template.
New
Opens a dialog box to edit the currently selected template.
Edit
Removes all selected templates.
Remove
Restores any predefined templates that have been removed.
Restore Re-
moved
Restores any predefined templates to their default configuration.
This action does not modify user-created templates.
Revert to De-
fault
Imports templates from an XML file in the file system.
Import
Exports all selected templates to an XML file in the file system.
Export
Edit Template dialog window
Name
The name of the template.
Context
Indicates the type of template. For BFlow templates, the context is always BFlowTest.
Automatically insert
Has no meaning for BFlow templates.
Description
The description of the template.
Pattern
The pattern of the template. This is the text inserted in the Create a New Infor LN Software Component
wizard when you select the template.
In the template pattern, you can use predefined template variables. Variables are resolved to their concrete
value when the template is evaluated in its context. You can specify variables using simple or full syntax. If
there are multiple possible matches for a variable, they are presented as proposals to the user.
To add a variable to the template pattern, click Insert Variable and select the desired variable from the list.
You can select general and LN-specific template variables.

## Preferences - Editor

Use this dialog window to specify your script editor preferences.
These settings only apply to the LN Studio Script Editor.
Marker Identifier
Determines the text that is added in the source code, when you add maintenance comments.
Allowed values
The name of the current Activity.
Activity Name
The ID of the business requirement to which the current activity belongs.
Activity Requirement
ID
The name of the current Software Project.
Project Name
The ID of the business requirement to which the current project belongs.
Project Requirement
ID
Example
Marker Identifier = "Activity Name", and your current activity is "myactivity".
In the Script Editor, you mark lines as new. The following maintenance comments are added:
•
Behind the first new line: " |#myactivity.sn ".
•
Behind the last new line: " |#myactivity.en ".
See "Comments" in the  Infor LN Studio Application Development Guide.
Show Mark Occurrences
If this check box is selected, Mark Occurrences is enabled, so occurrences of the selected element are marked
in the source code. See "Mark Occurrences" in the  Infor LN Studio Application Development Guide.
Highlight Matching Brackets
If this check box is selected, the script editor can highlight matching brackets in the source code.
Usage: Place the cursor directly behind a bracket. The corresponding bracket is highlighted automatically.
This functionality applies to the following types of brackets:
•
Parentheses: (, ).
•
Braces: {, }.
Remove Trailing Whitespaces on Save
If this check box is selected, the script editor removes trailing whitespaces (space and tab) of each line in the
source code during save actions.
Delay key manager
The number of milliseconds after which the editor's parser will react to the last key-event.
This only works if the editor is in asynchronous mode.
Max LOC of syn. behaviour
The maximum number of lines of code for which the editor can run in synchronous mode. For the remaining
lines, the editor switches to asynchronous mode.
Note:
In synchronous mode, the parser directly reacts to each key-event. As a result, all changes are colored
immediately.
If you enter 0 in this field, the editor always runs in asynchronous mode.
Max LOC of parser
The maximum number of lines of code the parser can handle.
If a script has more lines, the parser does not react anymore. Therefore, all editor functionality that requires
the parser's output drops out. This enhances the performance when editing very large scripts.
Max LOC of syntax highlighting
The maximum number of lines of code to which syntax highlighting can be applied.
If a script has more lines, the parser does not react anymore. Therefore, all editor functionality that requires
the parser's output drops out. This enhances the performance when editing very large scripts.
Background Color
Use this field to set the background color for your editor.
Choose one of the following options:
The default background color is white.
System De-
faults
Choose the color from a basic color schema or define custom colors.
Custom
Note:
The editor only uses this color for source code of checked out components. If a component is not checked
out, the source code is read-only and the editor uses the ReadOnly color.
ReadOnly
Use this field to set the background color for read-only source code, such as source code of components that
are not checked out.
Choose the color from a basic color schema or define custom colors.

### Preferences - Code Assist

Use this dialog window to specify your Code assist preferences.
These settings only apply to the LN Studio Script Editor.
See "Code Assist" in the  Infor LN Studio Application Development Guide.
Code Assist
Enable Code Assist
Select this check box to enable the code assist feature.
Present proposals in alphabetical order
If this check box is selected, Code assist presents the list of suggested completions in alphabetical order.
Automatically insert
If this check box is selected, and if there is only one completion proposal for the string you entered in the
Script Editor, code assist will automatically insert the proposal at the cursor position.
Example
In the Script Editor, you type " she " and press CTRL+SPACE. Code assist automatically inserts the following
text, because this is the only completion proposal available: " shell(command,mode) ".
Completion proposal background
The background color for the completion proposal.
Completion proposal foreground
The foreground color (text color) for the completion proposal.
Auto Activation
Enable auto activation
If this check box is selected, Code Assist starts automatically when you type the auto activation trigger
character.
Auto activation delay
The delay in milliseconds between the moment you type the auto activation trigger character, and the
moment Code assist starts automatically.
Auto activation trigger Char for Infor LN
The character that triggers the auto activation of Code assist. The default is a dot (.).

### Preferences - Folding

Use this dialog window to specify your Folding preferences.
These settings only apply to the LN Studio Script Editor.
See "Folding" in the  Infor LN Studio Application Development Guide.
Enable folding
If this check box is selected, you can fold and unfold the selected region types when you open a new editor.
If this check box is cleared, you cannot fold and unfold any region type in the script editor.
Collapse all selected region types when opening the Editor
If this check box is selected, all selected region types are collapsed automatically when you open the script
editor.
Folding these region types:
Functions
If this check box is selected, folding is enabled for functions.
Header
If this check box is selected, folding is enabled for header comments.
Macro's
If this check box is selected, folding is enabled for macros.
Section
If this check box is selected, folding is enabled for script sections, such as the declaration section, the
before.program section, and field sections in a UI script.

### Preferences - Syntax

Use this dialog window to specify syntax coloring preferences.
These settings only apply to the LN Studio Script Editor.
Limitations
The script editor does not recognize syntax patterns because no syntax parser is available in this release.
Therefore, if a variable has a name identical to a keyword such as "domain", "function", or "case", the variable
is colored as a keyword. For example:
•
You add the following code to the declaration section of a UI script: long case.
•
case is colored as a keyword, because the editor does not recognize it as a variable.
Syntax Coloring
Specify the syntax coloring settings for various elements in the program text.
To specify the syntax coloring settings for an element:
1
Select the element from the list.
2
Specify whether the element must be bold and/or italic.
3
Click the color button.
4
Select the color from a basic color schema or define custom colors.
Preview
Shows a preview of your syntax coloring settings.

### Preferences - Templates

Use this dialog window to create, edit, and remove templates.
These settings only apply to the LN Studio Script Editor.
To insert a template in the script editor, use the Code Assist feature.
Overview window
Use the check boxes to enable and disable templates. If a check box is selected, you can use Code Assist to
insert the corresponding template in your source code.
Use these buttons to manipulate and configure templates:
Description
Button
Opens a dialog box to create a new template.
New
Opens a dialog box to edit the currently selected template.
Edit
Removes all selected templates.
Remove
Restores any predefined templates that have been removed.
Restore Re-
moved
Restores any predefined templates to their default configuration.
This action does not modify user-created templates.
Revert to De-
fault
Imports templates from an XML file in the file system.
Import
Exports all selected templates to an XML file in the file system.
Export
Edit Template dialog window
Name
The name of the template.
Context
This is a standard Eclipse option that is not used by LN Studio.
Automatically insert
If this check box is selected, code assist automatically inserts the template at the cursor position, if the
template is the only completion proposal for the string you entered in the Script Editor.
Description
The description of the template.
Pattern
The pattern of the template. This is the text inserted in the editor when you select the template.
In the template pattern, you can use predefined template variables. Variables are resolved to their concrete
value when the template is evaluated in its context. You can specify variables using simple or full syntax. If
there are multiple possible matches for a variable, they are presented as proposals to the user.
To add a variable to the template pattern, click Insert Variable and select the desired variable from the list.
You can select general and LN-specific template variables.
This table shows the general template variables:
Description
Variable
Specifies the cursor position when you leave the template edit mode. This
is useful if the cursor must jump to another place than to the end of the
template, on leaving template edit mode.
${cursor}
The current date.
${date}
The dollar symbol '$'. Alternatively, you can use two dollar signs: '$$'.
${dollar}
The content of all currently selected lines.
${line_selection}
The current time.
${time}
The user name.
${user}
The content of the current text selection.
${word_selection}
The current year.
${year}
This table shows the LN-specific template variables:
Description
Variable
The name of the function which is used above this variable
${name}
The arguments of the function which is used above this variable.
${input_arg}
The return type of the function which is used above this variable.
${returnType}
Place holder
${output_arg}

## Preferences - Launching

Use this dialog window to specify your launching preferences.
When you launch a software component, the LN Studio checks whether the release of the corresponding
application matches the package combination in which the component is executed. If they do not match,
you may encounter problems during debugging.
In this dialog, you can specify whether/how the launch should continue if release and package combination
do not match.
Note:
•
The application release is specified in the Create a new Application dialog. The release is identical to
the Base VRC on which the software development is based.
•
The package combination depends on the runtime address connection points of the application's software
projects. A runtime address connection point is linked to a .bwc file. You can find the package combination
in the user data of the user account specified in this .bwc file. To view the user data, run the User Data
(ttaad2500m000) session. Alternatively, look in the Command field of the BW Configuration Properties
dialog.
Default Launch Mode
Specify how sessions are started by default.
Select an option. In the Configurations dialog, the corresponding launch mode is selected automatically.
Allowed values
•
Launch in BW
•
Attach to running Web UI
Continue if release does not match package combination
Use this field to specify whether/how the launch will continue if release and package combination do not
match.
Select one of the following options:
The session is launched anyway.
Al-
ways
The session is not launched.
Nev-
er
A warning is displayed and you can choose whether you want to launch the session.
Prompt
The default option is Prompt.

## Preferences - Multipage

Use this dialog window to specify preferences for the Multipage Editors.
Display the TDE overview page for all editors
If this check box is selected, a TDE Documentation tab is displayed in all multipage editors. This tab shows
an XML tree with the technical information on the software component's Technical Data Entity.
The information displayed in the TDE Documentation tab is primarily intended for support and
troubleshooting purposes. Therefore it is recommended to display the tab only in case of problems.
Path for Additional File attachments
The directory where LN Studio stores the additional files that you edit in the Additional File Editor.

## Views

### Preferences - Activity Explorer

Use this page to specify which additional information should be displayed in the Activity Explorer view.
Display Activity Requirement ID
If this check box is selected, the ID of the business requirement to which the activity belongs is displayed.
Requirements are usually stored in a requirement management or defect tracking system.
Display Activity Description
If this check box is selected, the description of the activity is displayed.

## Preferences - Workbench

Use this dialog window to specify whether the editor is opened automatically each time you add a new
resource to your workspace.
The script editor can start automatically, for example:
•
When you use the Get command in the Component Explorer view to add a component to your workspace.
•
When you use the Open Declaration (source) command in the script editor to view detailed information
on a function that is called in your source code and not present in your workspace.
•
During debugging, when you step into a function that is called in your source code, but not already
present in your workspace.
Automatically open the editor for a new resource
Use this field to specify whether the corresponding editor is opened automatically for a new resource.
This table shows the available options:
The editor starts automatically each time you add a component to your workspace.
Al-
ways
The editor does not start automatically when you add a component to your workspace.
Nev-
er
When you add a component to your workspace, the following question is displayed:
"Open editor for the new software component?"
Click Yes or No to answer the question.
Optionally, click the Remember my decision check box in the question window. Depending on
your answer to the question, this will change the Automatically open the editor for a new resource
preference setting to "Always" or "Never".
Prompt
The default option is Prompt.
Automatically check components after a change
If this check box is selected, LN Studio automatically verifies software components each time a component
is saved.
If this check box is cleared, components are not verified automatically. You must start the verification manually
through the Verify Component command in the shortcut menu in the Activity Explorer view.
For details, see "Verifying software components" in the  Infor LN Studio Application Development Guide.

## Preferences - Infor LN Configuration Management

Note:  This page is not located under Infor LN Studio Application preferences, but under Team preferences.
Use this dialog window to specify your Configuration Management preferences.
Checkout while editing
Indicates whether LN Studio must prompt you to checkout a software component when you edit the
component in the corresponding editor.
Select one of the following options:
You cannot check out a component while editing. To change a component, you must first check
out the component and then start the corresponding editor.
Nev-
er
You can check out a component while editing.
If you try to change a component, which is not yet checked out, you are prompted whether you
want to check out the component.
If you click Yes, the component is checked out so you can change it.
If you click No, the component is not checked out so you cannot change it.
Prompt
The default option is Prompt.
Decorations
Append version information to resource name
If this check box is selected, LN Studio appends the version and release information of the application to the
resource names displayed in the Activity Explorer view.
For example: 7.6_a4
Show image decoration for dirty resources
If this check box is selected, LN Studio displays a
decorator in the Activity Explorer view for each resource
not in sync with the LN server.
A resource is dirty if the version stored in your local workspace differs from the version on the LN server.
Resources can become dirty if the Build Automatically option is turned off: When you save changes you
make to a resource, the changes are saved in your local Eclipse workspace. However, the software component
on the LN server is not updated.
You must build the component to synchronize the local resource and the LN server. The
decorator
disappears automatically.
Text decoration for dirty resources
The character entered here is displayed as a prefix to the names of dirty resources in the Activity Explorer
view.
A resource is dirty if the version stored in your local workspace differs from the version on the LN server.
Resources can become dirty if the Build Automatically option is turned off: When you save changes you
make to a resource, the changes are saved in your local Eclipse workspace. However, the software component
on the LN server is not updated.
You must build the component to synchronize the local resource and the LN server. The prefix disappears
automatically.
End Activity Behavior
By default, close the activity
If this check box is selected, the activity is ended completely when you run the End Activity command in the
Activity Explorer. The activity disappears from the Activity Explorer.
If this check box is cleared, the activity is ended partially when you run the End Activity command in the
Activity Explorer. The activity is still present in the Activity Explorer.
