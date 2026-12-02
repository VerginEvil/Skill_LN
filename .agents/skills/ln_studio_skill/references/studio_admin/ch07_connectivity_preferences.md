# Connectivity preferences

> Source: `Infor LN Studio AdministrationGuide (Cloud and On-premises) 202612.pdf`

Under Infor LN JCA Connectivity in the preference pages, you can specify preferences related to JCA
connectivity. To open the preference pages, in Eclipse, select Windows > Preferences. The main preference
page contains the configuration of the connection points. There is a sub-page for configuring the logging
preferences.

## Connection Points Configuration

This page contains the connection points that are required to connect to one or more LN servers. Some
connection points are static and are always present in the list: ProjectServer, Debug,
RuntimeRepositoryConnection, and TestServerConnection. Other connection points are dynamic. Dynamic
connection points are added, by starting a wizard, at the time they are required. You cannot add new connection
points on this preference page.
To change the settings of a connection point:
1
Select the connection point in the list.
2
Click Edit. The configuration wizard starts.
3
On the first wizard page, you can either choose to share the connection and specify the shared connection
point, or choose an activation type. The available activation types depend on the connection point you
are configuring.
4
Depending on the choices on the first page, you may need to click Next and complete a second page.
5
Specify the required data for the selected activation type.
6
On the final wizard page, click Finish.
To test a connection point:
1
Select the connection point in the list.
2
Click Ping. A dialog box shows whether the test succeeded.

## Log Configuration

Use this page to specify the settings for logging the connection-related information to a log file. In case of
problems, a support engineer may ask for this information.
You can specify these preferences:
Enable logging
If this check box is cleared, no logging takes place. Select this check box to activate logging.
Location
Specify the complete path of the log file. The file name must end in ".log". Use the browse button to select
the folder in which the log file must be stored.
Application log level
Select the log level. This influences the amount of messages that are logged. These levels are supported:
•
Error
Only errors are logged.
•
Info
Errors and informational messages are logged.
•
Debug
Errors, informational messages, and debug messages are logged.
Limit file size
If no limit is specified, the log file grows when new messages are logged. If you specify a limit, by size or by
time, the log file does not grow indefinitely.
On size
If this check box is selected, the log file does not grow beyond a maximum size. If the maximum size is reached,
the existing log file is renamed by appending ".1" to the name, and a new log file is opened. Existing log files
that have previously been renamed are renamed to the next higher number: the ".1" file is renamed to ".2",
the ".2" file is renamed to ".3", etc. If the maximum number of log files is reached, the oldest one is deleted.
•
Maximum size
Specify the maximum size of the log in MB.
•
Maximum number
Specify the maximum number of log files that must be preserved. Example: if you specify "2" in this field,
at most 3 log files will be present in the log file location: the current log file and two older log files with
the extensions ".1" and ".2".
On time
If this check box is selected, the log file is renewed periodically. If the specified interval has elapsed, the
existing log file is renamed by appending a timestamp to the name, and a new log file is opened. Select one
of these intervals:
•
Daily
•
Half-daily
•
Hourly
