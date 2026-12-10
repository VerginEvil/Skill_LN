# Infor LN Project Server

> Source: `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf`

Infor LN Project Server is used to maintain Software Projects and Activities for Software Engineers that develop
software in LN Studio.
Project Server functionality is available in the Project Server perspective in LN Studio.
Note:  A number of screenshots in the documentation may be based on previous application releases. They
can differ slightly from your application screens. However, the described functionality is similar.

## Procedures

### Defining a software project

This topic describes how to define software projects and activities. The projects and activities are stored in
Project Server.
To define a software project:
1
Start LN Studio
2
Open the Software Project Explorer view
On the Windows menu, select Open Perspective, and then click Project Server.
The Software Project Explorer view is displayed in the Eclipse workbench.
3
Specify the project data
Complete these steps:
a
On the view's toolbar, or on the shortcut menu, select New Software Project. The Create a Software
Project dialog box is displayed.
b
Specify the project properties. See the online help of the dialog box.
c
Save the project and close the dialog box.
4
Add one or more activities to the new project
Complete these steps:
a
In the Software Project Explorer view, right-click the new project and select New Activity. The
Create a new Activity dialog box is displayed.
b
Specify the activity properties. See the online help of the dialog box.
c
Save the activity and close the dialog box.
The users, to which the activities are assigned, can now start developing software in the new project. They
can select the assigned activities in the Application perspective in the LN Studio workbench.

## Dialogs

### New Development Environment

Use this dialog to define a new development environment.
Name
The name of the development environment.
Hostname
The TCP/IP hostname or IP address of the LN server.
BSE path
The directory on the application server where the LN Software Environment resides.
Bshell
The logical name of the bshell, as specified in the ${BSE}/lib/ipc_info configuration file.

### Create a new Application

You can use the New Application dialog box to create a new application.
New Application window
To open the New Application dialog box, complete one of the following steps:
•
Right-click the Application Explorer view of LN Studio and, on the shortcut menu, select New Application.
•
Click the New Application button on the Application Explorer's toolbar.
To create a new LN Studio application, in the New Application dialog box, fill in the required fields and click
OK. The new application is created in the currently connected LN server as indicated by the Administrator
Connection Point in the Infor LN JCA Connectivity window.
The following section describes the fields of the New Application dialog box.
Note:  To view or modify the properties of an existing application, use the Application Properties dialog box.
This dialog box is identical to the window described here, except for the Application name field. When you
create a new application, specify an application name. When you modify an existing application, you cannot
change the application name (read-only field).
Application
Use the upper part of the dialog to specify basic application properties.
Application name
The name of the application.
When you create a new application, it is mandatory to specify an application name.
Allowed values
The application name identifies the application. Therefore, the application name must be unique in the
context of the connected LN server. The name can be any ASCII text with a maximum length of 30 characters.
Description
The description of the application.
Specifying an application description is optional.
Allowed values
The description is a (multi byte) text with a maximum length of 50 characters.
Release
The release of the application.
For LN applications, the release is identical to the Base VRC on which the software development is based.
See Applications.
Specifying a release is mandatory.
Note:  An LN Studio application is linked to the Base VRC of a PMC module. Within the PMC module, the
package VRCs are linked to the export VRC of the PMC Base VRC.
Allowed values
To specify a value for this field, select a release from the drop-down list.
Base
This field is not yet implemented.
Note:  You can access the field and select a value from the list. However, this value is ignored by the LN
Studio. Therefore, you are recommended to leave this field empty.
InContext Reference Model
The application's InContext Reference Model.
Related topics
•
"InContext Modeling" in the  Infor LN Studio Application Development Guide
•
Infor Enterprise Server InContext Modeling Development Guide
Use SCM
If this check box is selected, the software components developed or modified in LN Studio are managed with
the Software Configuration Management (SCM) tool of the connected LN environment.
Use SCM to perform version management for packages linked to the application, or for the individual activities
of the application. To use SCM for the version management of the packages, SCM must be enabled for the
associated Project VRC on the LN server. If SCM is not enabled, you cannot add a package from this VRC to
the application.
See "Activity based development" in the  Infor LN Studio Application Development Guide.
Packages
Use this tab to link packages to the application.
Package
A package linked to the application.
In LN Studio, you can link packages to an application. These packages must have a VRC that corresponds
with the Export VRC of the Base VRC of the PMC module. This must also match the Base VRC of the application.
This Export VRC contains the application data with the linked packages. LN Studio will automatically create
such an Export VRC, if no such VRC is available.
The Packages field displays a table with the packages that have been linked to the application. These
packages have the same Base VRC as the application. The table shows the name of the packages and the
package description. An additional field indicates whether the package is used.
To link packages to the application:
1
Click Add. An empty package record is added to the Packages grid. Then, in the Package field, select a
package from the drop-down list. This list contains all the packages linked to the application's Base VRC.
After you select a package, the package name and description are displayed in the grid.
Note:  To add all packages at the same time, click Add All.
2
To indicate whether a package is used in the application, select or clear the corresponding Active check
box in the grid.
Note:  You require special authorization to create or modify applications linked to a Base VRC of a standard
LN release. To make a customization for a particular customer, copy the application to the customer's
application.
Description
The description of the package.
This field is read-only. The specified description is derived from the selected package.
Active
If this check box is selected, the package of the application is changed or modified in LN Studio.
Allowed values
The check box is cleared.
Languages
Use this tab to link software languages to the application.
Language
A software language linked to the application during development time.
Important
If you use the Language Translation Support functionality, to translate labels or other user interface
components, do not add secondary software languages to an application. Only use secondary software
languages for small translations performed by a software developer, outside the framework of the LTS
export/import mechanism.
The term "software language" refers to a language used by the application to communicate with the
application user. Therefore, when you run the application, the text on the buttons, commands, menus,
messages and so on, are expressed in one of the software languages linked to the application.
You can link multiple languages to an application, depending on the language packs installed on the
application's LN environment.
An LN Studio application can have two types of languages: primary and secondary. Each application must
have only one primary language. This is the development language and used to display the editable
components throughout the user interface of LN Studio. If any references are made to another component,
this reference is expressed in the primary language. By default, the primary language is 2. If you do not specify
a primary language, English is used.
Apart from the primary language, an application can possess multiple secondary languages. These can be
considered as translations of the expressions in the primary language. You can view and modify these
translations in the editor of the concerned software component. The translations are used when running
the application in a mode for a particular secondary language, determined by the language of the user.
The Languages field displays a table with all languages linked to the application. These languages must be
installed on the LN server connected to LN Studio through the Administrator connection point. The table
shows the name of the languages and the language descriptions. An additional field indicates whether the
language is a primary or secondary language.
To link a new language to the application, complete the following steps:
1
Click Add. An empty language record is added to the Languages grid.
2
In the Language field, select a language from the drop-down list. This list contains all the packages
installed on the connected LN server. After you select a language, the language code and language
description are entered in the grid.
3
To indicate whether the language acts as primary language, select or clear the Primary check box.
Description
The description of the language.
This field is read-only. The specified description is derived from the selected language.
Primary
If this check box is selected, the current language will act as the primary language of the application. If this
check box is cleared, the current language is a secondary language.
Note:
If you set the primary language of the application, any language that was previously the primary language
will automatically be marked as a secondary language.
Allowed values
The check box is cleared.
Documentation
Documentation
Use this field to specify additional information.

### Create a Software Project

Use this dialog box to create a Software Project.
Project
Project name
The project name.
Description
The project description.
Requirement ID
The ID of the business requirement to which the project belongs (requirements are usually stored in a
requirement management or defect tracking system).
Partial End Allowed
If this check box is selected, you can partially end the activities linked to the project. When you end an activity,
you can select the components for which the activity is ended. These components are checked in to the
project VRC, while the other components stay available in the activity VRC.
See Developing software components.
If this check box is cleared, you can only end activities in their entirety.
Sharing Activities Allowed
If this check box is selected, each activity linked to the project can be assigned to multiple users.
If this check box is cleared, each activity can be assigned to only one user.
Note:
When you open a shared activity, the components developed by other users are not displayed automatically.
To display these components, recover the activity. See the online help of the Recover activity dialog.
If sharing activities is used in combination with activity context, all assignees of an activity must use the same
context. Otherwise, the assignees will get different results when they recover an activity, or when they launch
or debug a session.
Integration With PMC
If this check box is selected, you can create delivery activities in the project, and deliver components from
Project Server. When you end a development activity, you are prompted to deliver the activity and create a
PMC solution.
See Delivering software components.
If this check box is cleared, the PMC integration is disabled. You cannot deliver the components from Project
Server. You can perform the PMC delivery from the LN server instead.
Repository
Development Environment
The LN environment in which the software for the project is developed. Select the environment from a
drop-down list.
Application
The application to which the project belongs. Select the application from a drop-down list.
Documentation
Use this field to enter additional documentation about the project.

### Create a new Activity

Use this dialog box to create an activity.
Project
Project name
The software project to which the activity belongs. Select a project from the drop-down list.
Description
The description of the selected project.
Activity
Name
Specify an activity name.
Description
Specify an activity description.
Type
Select an activity type from the drop-down list.
If the activity is intended for software development, select one of the following types:
•
Enhancement
•
Change request
•
Miscellaneous
•
Defect (intern)
•
Defect (extern)
If the activity is intended for software delivery through PMC, select the "Delivery" type.
Note:  You can only select the "Delivery" type if the Integration With PMC check box is selected in the
properties of the project to which the activity belongs.
Requirement ID
The ID of the business requirement to which the activity belongs (requirements are usually stored in a
requirement management or defect tracking system).
Owner
The software engineer who owns the activity. Select a software engineer from the drop-down list.
The owner can open the activity, develop components in the activity, reassign the activity, and end the
activity.
Assignees
Assignee
The software engineers to which the activity is assigned. The assignees can open the activity and develop
components in the activity. However, only the owner can end the activity.
To add an assignee, click Add and select a software engineer from the drop-down list.
The Assignees grid is only available if the Sharing Activities Allowed check box in the software project's
properties is selected.
If sharing activities is not allowed, the Add button is disabled, and the system automatically adds the owner
of the activity as assignee. This change is displayed only after you re-open the dialog box.
Documentation
Specify documentation about the activity.
Finish
Saves the new activity and closes the dialog box.
Finish and Open
Saves the new activity and closes the dialog box. Automatically switches to the Application perspective and
opens the new activity in the Activity Explorer view.

### Compile activity overview

This dialog box shows an overview of the components that were compiled, for example when you closed an
activity.

### Project Server View Filter

Use this dialog box to specify filter criteria for the Software Project Explorer view. To apply the filter, click
OK. The filter criteria are stored. The next time you open the view, the filter is applied automatically.
Show Projects with status
Select one or more project statuses. The view only shows projects that have one of these statuses.
Show empty projects
Use this field to easily recognize empty projects in the view.
If this check box is cleared, a + sign is displayed before all projects in the view.
If this check box is selected, the + sign is not displayed before empty projects.
Show Activities with status
Select one or more activity statuses. The view only shows activities that have one of these statuses.
Show Activities of all users
If this check box is selected, the view shows activities of all users. If this check box is cleared, the view only
shows your own activities.
Name starts with
If you select the check box, you can specify one or more characters. The view shows activities whose names
start with the specified characters.
Note:  The filter is case sensitive.

## Perspectives

### Project Server perspective

The Project Server perspective provides functionality for project managers and administrators.
This table shows the views in the perspective:
Project managers use this view to maintain software projects and activities
on the Project Server.
For details on the procedure to define projects and activities, see Defining a
software project on page 44.
Software Project Explorer
view
Administrators use this view to create and maintain the applications for
which the software projects are defined.
For more information on the administrator's tasks, see the  Infor LN Studio
Administration Guide.

### Application Explorer view

## Views

### Application Explorer view

Use the Application Explorer view to add, maintain, and remove development environments and applications.
An application is a software application developed in the LN Studio. Each application is linked to a Base VRC.
For each application, one or more projects can be defined, in which the software engineers develop their
software components.
A development environment is a BSE environment on an Infor LN server, in which the software engineers
develop software components.
The Application Explorer view is part of the Infor Project Server perspective.
Toolbar
The toolbar of the Application Explorer view includes the following buttons:
Starts a dialog box where you can view or modify the properties of the
selected item.
Properties
Starts the New Development Environment dialog box. Here, you must
enter the properties for a new development environment.
Create a new development en-
vironment
Starts the Create a new Application dialog box. Here, you must enter
the name, release, and other properties for a new application.
New Application
Contains the New Application command.
Menu
Note:  The remaining buttons are standard Eclipse commands. For details on these buttons, see "User interface
information" in the Workbench User Guide.
Shortcut menu
To open the shortcut menu, right-click on a resource in the view:
This menu provides the following LN Studio-specific commands:
Starts the New Development Environment dialog box. Here, you must
enter the properties for a new development environment.
New Development Environ-
ment
Starts the Create a new Application dialog box. Here, you must enter the
name, release, and other properties for a new application.
New Application
Starts a dialog box where you can view or modify the properties of the
selected item.
Properties
Removes the selected item.
Delete
For details on the remaining commands, see "User interface information" in the Workbench User Guide.
Icons
The following icons are displayed in the Application Explorer view:

### Software Project Explorer view

The Software Project Explorer view provides a hierarchical view of the projects, activities, and modified
software components in the Project Server. See the following figure for an example.
This table describes the different nodes in the previous figure:
Description
Nr. in figure
Project
1
Development Activity
2
Modified LN software component
3
Delivery Activity
4
Toolbar
The toolbar of the Software Project Explorer view contains the following buttons:
Shows the properties of the selected project or activity.
For details on the project and activity properties, see the description
of the Create a Software Project and Create a new Activity dialog
boxes.
Properties
Adds a project on the project server.
New Software Project
Adds a new activity to the selected project.
New Activity
Compiles the software components in the selected closed activity.
Use this command if the automatic compilation during the ending of
the activity has failed, and the problem that caused the compilation
error is solved.
Example:
•
Activity B is part of the context of activity A. A UI script in activity
A calls a DLL that belongs to activity B. The DLL is not compiled
yet.
•
Activity A is ended by its owner. The compilation of the UI script
fails, because the DLL in activity B is not compiled. Activity A is
closed anyway.
•
Activity B is ended by its owner. The DLL is compiled automatically
and the activity is closed.
•
The owner of activity A can now use the Compile closed activity
at development system option to compile the UI script in the
closed activity A.
Compile closed activity at devel-
opment system
Deletes the selected project or activity.
Note:
•
You cannot delete a project, if the project status is Created or Act
ive.
•
This option does not undo the software modifications performed
within the project or activity that are already checked in.
Delete selected item
Contains these menu items:
•
New Software Project
•
New Activity
•
Compile closed activity
•
Filters
This command starts a dialog box where you can specify filter
criteria for the Software Project Explorer view.
See Project Server View Filter on page 51.
Menu
Note:  The remaining buttons are standard Eclipse commands. For details on these buttons, see "User interface
information" in the Workbench User Guide.
Shortcut menu
To open the shortcut menu, right-click on a resource in the view.
This menu contains most of the toolbar commands.
Icons
The following icons are displayed in the Software Project Explorer view:
