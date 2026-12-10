# Integration preferences

> Source: `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf`

## Configuration

This section describes the configuration of Infor LN Studio related to the development of Business Interfaces.
These preference pages are available:
•
Infor LN Studio Integration
This page contains some general preferences.
•
Business Interface Test Tool
On this page you can set the configuration for testing Business Interface Implementations.
•
Colors
With the Colors preferences of LN Studio Integration, you can set the colors of the graphical modelers
and textual editors that you use for Business Interface modeling.
•
Default Libraries
On this page you can specify some libraries that will automatically be included in new Interface projects.
•
Default Related Software Projects
On this page you can specify a set of related software projects.
•
Generators - Infor LN Implementation
With the Infor LN Implementation preferences of the Generators, you can set the VRC of the LN server
for which you generate the Business Interface Implementation.
To navigate to the preference pages of LN Studio, select Windows > Preferences. In the Preferences window,
expand the Infor LN Studio Integration folder and select one of the preference options.
Note:  To generate proxies for old BDEs (version 6.1 only!)
The Business Interfaces you develop with LN Studio do not use proxies. However, to remain backwards
compatible, LN Studio still contains functionality to generate BDE Proxies for the business interface definitions
(BIDs) that you created with Integration Studio 6.1.
You can configure the involved Proxy Generators using the .NET Proxy and Java Proxy preferences of the LN
Studio Generators. For detailed information, see the online Help of LN Studio.

## General preferences

Use this page to specify the location of the "output" and "model" folder in the Integration project. The default
values should suffice for most users.
The page contains these additional settings:
Automatically save dirty editors before refactoring
If this check box is selected, editors with unsaved changes are saved automatically when performing a
refactoring action. If this check box is cleared, a warning window is displayed when you try to perform a
refactoring action.
Validate on differences between base and specialized Interface Definitions and generate warnings
If this check box is selected, an automatic check is performed when you save a specialized interface definition.
This reduces the performance. Optionally, to improve performance, clear this check box.
Prefer objects in libraries when automatically fixing references during import
During an import, duplicate datatypes can be found because the same datatypes can exist in the importer
and in the libraries. If this check box is selected, in case of duplicates, the importer creates references to the
datatypes from the library, rather than to the datatypes in the importer.
Number of import from folders in history
The number of entries in the list in the Import page.

## Business Interface Test Tool preferences

Use this page to set the configuration for testing Business Interface Implementations.
Allow a manual change of the request xml for a Test
If this check box is selected, you can manually edit the XML documents, which are used as a request for a
Business Interface, such as a SyncBOD or a Request BDE message.
If this check box is cleared, you cannot edit the XML request documents LN Studio generated from the
specified test parameters.
Note:  We do not recommend that you manually edit a generated request. because this can result in an
incorrect request and might cause problems when you execute the test. Therefore, this check box is cleared
by default.

## Color preferences

Use this page to customize the colors that are used in the graphical modelers and text editors used for Business
Interface modeling. Select the Graphical Modelers tab to define the colors of the graphical elements in the
modelers. Select the Editors tab to define the colors of the text-based editors. You can change any color by
clicking on the colored button. A Color dialog box, in which you can select the desired color, is displayed.

## Defining a set of default libraries

When creating an interface project, default libraries are automatically included in the project.
To define default libraries:
1
In Eclipse, select Windows > Preferences.
2
In the left-hand navigation pane of the Preferences window, select Infor LN Studio Integration > Default
Libraries.
3
To add a library, click Add. A file selection dialog box, in which you can navigate to an existing library, is
displayed.
4
Select the library and click Open.
You can include the default libraries in two different ways. If you select the Link the Libraries to the project
option, the new Interface project will contain links to the default libraries. If you select Copy the Libraries
to the project, the new Interface project will contain copies of the libraries.
To remove a library from the set of default libraries, select the library in the list, and click Remove.

## Defining a default set of related software projects

You can define a default set of related software projects. When you create a new interface project, these
default projects will be linked as related software projects. The related software projects are relevant when
developing business interface implementations. When you generate Infor LN implementations, you can
generate the libraries for those implementations in activities of these related software projects.
Note:  The following procedure is optional. We recommend that you define related projects, but this is not
mandatory.
To define the default set of related software projects:
1
In Eclipse, select Windows > Preferences. The Preferences window is displayed.
2
In the left-hand navigation pane of the Preferences window, select Infor LN Studio Integration > Default
Related Software Projects. The Default Related Software Projects dialog box is displayed.
3
To add a related software project, click Add.
4
Specify this information:
Name
Select a software project from the list.
Is Integrated
If this check box is selected, you can use components of the software project when you are editing hooks
in a business interface definition. For example, in the hook editor, you can use the Open Declaration
command to open components of the related software project.
5
Click OK.
To remove a software project from the list, right-click the entry in the list and select Delete.

## Preferences of Infor LN Studio Implementation Generator

This section describes the preferences of the LN Studio Implementation Generator. With this generator, you
can generate the runtime code for an implementation on an LN application server.
Before you can generate Business Interface runtime code, you must specify the version, in other words, the
VRC in which the Business Interface runtime will be created. You must set the version on the Preferences page
of the LN Studio Implementation Generator. To access this page, in the Preferences dialog box, select Infor
LN Studio Integration > Generators > Infor LN Implementation. To open the Preferences dialog box, select
Window > Preferences.
The Major Version, Minor Version and optional Subordinate Version refer to what is called the Base VRC in
LN. To view the available base VRCs, run the Base VRCs (ttpmc0110m000) session in LN. If no base VRC exists
that corresponds to the VRC in which you must generate the Business Interface runtime, you must create a
base VRC in LN.
To determine the actual package VRC that is used, the LN Studio Implementation Generator uses these criteria:
•
Takes the package from the value specified for the Implementation Identifier property of the Business
Interface Implementation.
•
Takes the VRC from the Export VRC, as defined in the Base VRCs (ttpmc0110m000) session.
Note:  To develop in the resulting package VRC, you must have sufficient authorizations. In Infor development,
the VRC that you must use is a VRC that is open for development or maintenance. In a customer environment,
the VRC is a customization VRC, such as B61C_a_cust.
This table shows the preferences of the LN Studio Implementation Generator:
Description
Preference property
Version number of the Base VRC.
Major Version
Release code of the Base VRC.
Minor Version
Customer code of the Base VRC.
Subordinate Version
