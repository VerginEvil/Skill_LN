# BDE web services

> Source: `Infor LN Studio IntegrationDevelopment Guide (Cloud andOn-premises) 202612.pdf`

For each generated BDE, you can use a SOAP-based web service. When you generate the BDE implementation,
also a WSDL is generated. This WSDL is stored on the LN system.
You can deploy the generated BDE on the Deployed Web Services administration page in the Infor Enterprise
Server Connector for Web Services. Deploying a BDE is not required in an MT environment.
For more information about the connector, see the  Infor Enterprise Server Connector for Web Services
Administration and User Guide.
In an on-premises environment, you can download the BDE WSDL from the Web Services Status administration
page in theConnector for Web Services. In an MT environment, you can download the WSDL from the LN
system through the Business Objects (ttadv7500m000) session.
Based on the WSDL file, you can create your own client application to run BDE methods on an LN system.
When using Infor ION API on premises, you must create an entry in the available APIs for LN in the ION API
administration pages.
