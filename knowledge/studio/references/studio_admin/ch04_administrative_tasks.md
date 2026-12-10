# Administrative tasks

> Source: `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf`

## Preparing for multi-tenant cloud development

To connect to an LN environment that runs in the multi-tenant cloud, you must perform some special actions.
You cannot use BW, Rexec, or BaanLogin to connect to the LN system. Instead you must use HTTPS to connect
to an LN UI server in the cloud. The LN UI server provides access to the LN environment. The HTTPS connection
requires OAuth 2.0 authentication. All LN Studio users must know the OAuth 2.0 related settings, otherwise
they cannot establish a successful connection.
To prepare for multi-tenant cloud development:
1
Register LN Studio as authorized app in the cloud. To perform the registration, use the ION API application
within the Infor Ming.le™ portal. See the  Infor ION API Administration Guide.
a
Add a non-Infor authorized app of the Web Application type.
b
Add a description. Specify LN Studio.
c
Set the Redirect URL to oob://localhost/lnstudio.
d
You can set the Authorized Javascript Origins to http://localhost.
e
Download the credentials.
This results in a file with .ionapi extension. All LN Studio users require this file to create a connection
to the cloud.
2
Verify that the settings in the .ionapi file are correct. To do that, configure your Project Server connection
point.
See Specifying additional settings for multi-tenant cloud development on page 14.
a
Create a cloud environment using the .ionapi file.
b
Start the Configuration wizard for the Project Server connection point.
c
On the second page, specify the correct LN UI environment name.
d
Verify that the wizard specified the correct Service Endpoint URL. If not, you must instruct the LN
Studio users to specify a correct value here.
e
Finish the wizard and verify that the ping succeeds.
3
If the .ionapi settings are correct, distribute this file to all LN Studio users. You can distribute the file
through email, or you can publish the file on a network share or on a local HTTP server. The .ionapi file
contains sensitive information, so ensure it is not visible to unauthorized persons.
4
Supply the LN Studio users with the information they require to configure a cloud connection. As a
minimum, they must know the location of the .ionapi file and the name of the LN UI environment.

## Defining a development environment

This topic describes how to define a development environment. For each development environment, you
can define one or more Applications.
To define a development environment:
1
Start LN Studio
2
Open the Project Server perspective.
Select Window > Open Perspective > Other. A list of perspectives is displayed. Select Project Server
and click OK.
The Application Explorer is displayed.
3
Specify the development environment properties
On the view's toolbar, click Create a new development environment. The New Development
Environment dialog is displayed. In this dialog, specify the development environment properties, such
as Hostname and BSE path. See the dialog's online help.
Save the environment and close the dialog. The new environment is displayed in the Application Explorer
view.
4
Configure the Administrator connection point for the new environment
Complete these steps:
a
Click on the triangle icon of the new development environment. Two sub folders, Applications and
Localizations, are displayed.
b
Click on the triangle icon of the Applications or Localizations folder. You are prompted to configure
an Administrator Connection Point.
c
In the question window, click Yes.The Configure Connection point wizard starts.
d
Specify the properties for the connection point.
Points of attention
•
Select the appropriate activation type:
•
To connect to an on-premises installation of LN, select the BW, Rexec, or BaanLogin activation
type, and specify the corresponding settings.
•
To connect to a multi-tenant cloud installation of LN, specify the HTTP-OAuth2 activation
type.
•
To connect to a single-tenant cloud installation, specify the HTTP-Basic activation type.
•
Select company number 000.
•
The application and project data can reside in the same LN environment. If so, you can share
the Administrator and ProjectServer connection points. As a result, only one bshell is used to
connect to the server, instead of two. This improves the performance.
For details, see the wizard's online help.

## Defining an application

This topic describes how to define an Application. For each application, you can define a project in which the
software engineers can develop their software components.
Note:  Before you can define an application, you must define one or more development environments and
the corresponding Administrator Connection Points.
See Defining a development environment on page 19.
To define an LN application:
1
Start LN Studio
2
Open the Project Server perspective.
Select Window > Open Perspective > Other. A list of perspectives is displayed. Select Project Server
and click OK.
The Application Explorer is displayed.
3
Specify the application properties
Complete these steps:
a
In the view, right-click the development environment for which you want to define an application.
b
On the shortcut menu, select New Application. The New Application dialog is displayed.
c
Specify the application properties, such as application name, description, and release.
For details, see the dialog's online help.
Note:  You can now define one or more projects for the new application. See Defining a software project on
page 44.

## Code freeze procedure

A code freeze is performed when the development process reaches a certain milestone. Development is
stopped in the current VRC and started in a new derived VRC. Certain activities might still be open and
developers may want to continue working in the new VRC, on the components in these activities.
The code freeze procedure handles the move of these components and the update of the involved activities
and configuration management settings.
Two types of code freeze are distinguished:
•
Intermediate code freeze.
An existing software project is linked to a new VRC, which is used as the export VRC for the application.
See Intermediate code freeze on page 21.
•
Final code freeze.
A new application and project and a corresponding VRC are created. All activities are moved to the new
project.
See Final code freeze on page 23.

### Intermediate code freeze

When you perform an intermediate code freeze, the current project is linked to a new project VRC, which is
used as the export VRC for the application.
Note:
•
The code freeze creates new activity VRCs derived from the new project VRC and, if SCM is active, new
private VRCs derived from the new activity VRCs.
•
All involved activities stay linked to the current project.
•
The application and its Base VRC do not change.
Example
This diagram shows a VRC structure before an intermediate code freeze. SCM is active.
This diagram shows the VRC structure after an intermediate code freeze.
The new VRC structure contains:
•
A new project VRC and a new SCM project VRC.
•
New activity VRCs derived from the new project VRC.
•
New private VRCs derived from the new activity VRCs.
Intermediate code freeze procedure
1
Create new project VRC.
Start the Package VRCs (ttadv1511m000) session and create a new project VRC. Then, start the
Directories of Software Components (ttadv1115m000) session and specify the directories to store the
software components of the new VRC.
2
If SCM is active for the old project VRC, activate SCM for the new project VRC.
a
Start the (De)activate SCM and Component Management by Package VRC (ttscm0501m000)
session. The session shows a list of VRCs.
b
Select the project VRC. On the appropriate menu, select Activate SCM (and CM). The Activate SCM
and Component Management by Package VRC (ttscm0110s000) session starts.
c
Select the new SCM VRC and click OK.
See "To use the Software Configuration Management system (SCM)" in the LN Web Help.
3
Generate new VRCs for the involved activities.
a
Start the Code Freeze (ttadv1222m000) session.
b
Clear the Final Code Freeze check box.
c
In the Source VRC field, select the old project VRC.
d
In the Target VRC field, select the new project VRC.
e
Select the full range of activities.
f
Select the Update Export VRC in Base VRC's check box, so the new project VRC becomes the export
VRC of the application's base VRC.
If this check box is cleared, you must use the Base VRC's (ttpmc0110m000) session to assign the
new project VRC as the export VRC.
Note:  LN Studio users must not recover their activities before the new project VRC is assigned as
the export VRC.
g
Click Move. The session performs these actions:
•
Creates new activity VRCs, derived from the new project VRC.
•
Creates, if SCM is active, new private VRCs derived from the new activity VRCs.
•
Moves components from the old activity and private VRCs to these new VRCs.
•
Removes the old activity and private VRCs.
4
Inform the LN Studio users the code freeze is finished.
The users must recover their workspace.
•
Note:  This recovery must be performed after the new project VRC is assigned as the export VRC for
the application's base VRC. See step 3 in this procedure.
•
The users must select the Recover existing activity files check box in the Recover activity dialog
box.
See Recovering an activity.

### Final code freeze

When you perform a final code freeze, you must create a new application and a new project. The new project
is linked to a new project VRC, which is used as the export VRC for the application.
Note:
•
The code freeze creates new activity VRCs derived from the new project VRC and, if SCM is active, new
private VRCs derived from the new activity VRCs.
•
All involved activities are moved to the new project.
Final code freeze procedure
1
Create new project VRC.
Start the Package VRCs (ttadv1511m000) session and create a new project VRC. Then, start the
Directories of Software Components (ttadv1115m000) session and specify the directories to store the
software components of the new VRC.
2
If SCM is active for the old project VRC, activate SCM for the new project VRC.
a
Start the (De)activate SCM and Component Management by Package VRC (ttscm0501m000)
session. The session shows a list of VRCs.
b
Select the project VRC. On the appropriate menu, select Activate SCM (and CM). The Activate SCM
and Component Management by Package VRC (ttscm0110s000) session starts.
c
Select the new SCM VRC and click OK.
See "To use the Software Configuration Management system (SCM)" in the LN Web Help.
3
Define new base VRC.
Start the Base VRCs (ttpmc0110m000) session and create a new Base VRC. In the Export VRC field,
select the new project VRC.
4
Start LN Studio and define a new application.
Note:  Take care of the following when you specify the properties of the new application in the New
Application dialog box:
•
In the Release field, select the new base VRC created in the previous step.
•
If SCM is active for the new project VRC, select the Use SCM check box. If SCM is not active, clear the
check box.
•
In the lower part of the dialog box, specify the appropriate packages and languages.
See Defining an application on page 20.
5
Start LN Studio and define a new software project.
Note:  In the Application field in the Create a Software Project dialog box, select the new application
created in the previous step.
See Defining a software project on page 44.
6
Move activities to the new project.
a
Log on to the project server and start the Final Code Freeze (tlprj1220m000) session.
b
In the Source Project field, select the old project.
c
In the Target Project field, select the new project.
d
Select the full range of activities.
e
Click Move. The session moves the activities to the new project.
7
Generate new VRCs for the involved activities.
a
Start the Code Freeze (ttadv1222m000) session.
b
Select the Final Code Freeze check box.
c
In the Source VRC field, select the old project VRC.
d
In the Target VRC field, select the new project VRC.
e
Select the full range of activities.
f
Click Move. The session performs these actions:
•
Creates new activity VRCs derived from the new project VRC.
•
Creates, if SCM is active, new private VRCs derived from the new activity VRCs.
•
Moves components from the old activity and private VRCs to these new VRCs.
•
Removes the old activity and private VRCs.
8
Inform the LN Studio users the code freeze is finished.
For each activity involved, users must complete these steps:
a
Delete the activity, including all files, from the local workspace. To do this, right-click the activity in
the Activity Explorer and select Delete. A confirmation question appears. Select Also delete contents
and click Yes.
b
Open the activity again.
Note:  In the Open an Activity - Select Project dialog box, the users must first select the new software
project from the list, and then select the activity.
c
Recover the activity.
Note:  The users must select the Recover existing activity files check box in the Recover activity
dialog box.
See Recovering an activity.
