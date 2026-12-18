# Infor LN Studio Component XML Schema Reference

This reference documents the **Infor LN Studio 10.8 Build 0640** (`tde_schema_0640.json`) Single-Line TDE XML structures across all 12 managed component archetypes (plus `chart` `.cha` -> `<DR_Chart>` BDE registration):
1. Tables (`.tbl` -> `<DR_Table>`)
2. Domains (`.dmn` -> `<DR_Domain>`)
3. Labels (`.lbl` -> `<DR_Label>`)
4. Sessions (`.ses` -> `<DR_Controller>`)
5. Libraries & Extensions (`.lib` -> `<DR_Module>`)
6. Menus (`.mnu` -> `<DR_Menu>`)
7. Reports (`.rpt`, `.rptdsrc` -> `<DR_Report>`)
8. Messages (`.msg` -> `<DR_Message>`)
9. Questions (`.qst`, `.que` -> `<DR_Question>`)
10. Include Functions (`.fnc`, `.fun` -> `<DR_Module>` `<type>function</type>`)
11. Additional Files (`.add` -> `<DR_AdditionalFile>`)
12. Business Objects (`.bus` -> `<DR_BusinessObject>`)

> **Global XML Envelope Rules (`tde_schema_0640.json`):**
> - Every file begins with `<?xml version="1.0" encoding="UTF-8" standalone="no"?>` followed by a **bare** `<DR_*>` root element (no synthetic `xmlns` attributes).
> - All 12 generators escape `&`, `<`, `>`, `"`, `'` in text nodes and wrap multi-line scripts in `<expression>` (or CDATA), serialized on disk with zero inter-tag newlines outside `<![CDATA[...]]>`, `<expression>`, `<content>`, and `<documentation>`.
> - `save-component` / `build` increments `<editorSaveBatchNr>`; `Put` synchronizes `<cmSaveBatchNr>` from `<editorSaveBatchNr>` strictly for `session` (`DR_Controller`) and `table` (`DR_Table`).

---

## 1. Table Schema (`.tbl`)

Root element is bare `<DR_Table>`. Supports `<IndexColumn><column>`, `<TableRelationship>` (with `<companyField>`), `<Column>` (`<additionalInstructions>columnDepth:...</additionalInstructions>`, `<ColumnRelationship>` for `combined` columns, `<isPrimaryKey>`, `<isUnique>`, `<isMandatory>`, `<isNullable>`), and optional `<DR_Module>` (`has_dal: false` omits DAL).

*(Pretty-printed below for readability; serialize on disk as single-line XML.)*

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Table>
  <description>Billing Batch Header</description>
  <versionID>B61O_a_ext</versionID>
  <type>table</type>
  <name>txcmg011</name>
  <Version>
    <ObjectID/><classID/><checkInLabel/><documentation/>
    <isExpired>no</isExpired><isCheckedOutParallel>no</isCheckedOutParallel><isCheckedOut>no</isCheckedOut>
    <modificationDateTime>1970-01-01T00:00:00Z</modificationDateTime><modifiedBy>agent</modifiedBy>
    <creationDateTime>1970-01-01T00:00:00Z</creationDateTime><createdBy>agent</createdBy>
  </Version>
  <descriptionReference>txcmg011</descriptionReference>
  <Attachment><type>relnotes</type><name>txcmg011</name></Attachment>
  <Attachment><type>techdoc</type><name>txcmg011</name></Attachment>

  <Index>
    <descriptionReference>txcmg011001</descriptionReference>
    <description>Primary Index</description>
    <IndexColumn>
      <sortingOrder>asc</sortingOrder>
      <column>btno</column>
      <position>1</position>
    </IndexColumn>
    <isActive>true</isActive>
    <isPrimaryKey>true</isPrimaryKey>
    <isUnique>true</isUnique>
    <name>1</name>
  </Index>

  <TableRelationship>
    <companyField>comp</companyField>
    <toTable>tccom100</toTable>
    <TableRelationshipColumn><to>bpid</to><from>bpid</from></TableRelationshipColumn>
    <deleteRule>not_delete_restricted</deleteRule>
    <updateRule>restrict</updateRule>
    <referentialIntegrityCheck>true</referentialIntegrityCheck>
    <multiplicity>one_to_many</multiplicity>
    <type>association</type>
    <name>ref_tccom100</name>
  </TableRelationship>

  <Column>
    <descriptionReference>txcmg011.btno</descriptionReference>
    <description>Batch No</description>
    <additionalInstructions>columnDepth:0</additionalInstructions>
    <isPrimaryKey>true</isPrimaryKey>
    <isUnique>true</isUnique>
    <isNullable>false</isNullable>
    <isActive>true</isActive>
    <isMandatory>true</isMandatory>
    <position>1</position>
    <datatype>
      <Facet><value>9</value><type>totalDigits</type></Facet>
      <nativeDatatype>3</nativeDatatype>
      <name>tcmcs.long</name>
    </datatype>
    <type>simple</type>
    <name>btno</name>
  </Column>

  <documentation/>
  <!-- Optional Embedded DAL 2 Script (omitted when has_dal: false) -->
  <DR_Module>
    <description>Billing Batch Header</description>
    <versionID>B61O_a_ext</versionID>
    <type>library</type>
    <name>txcmg011</name>
    <Version>...</Version>
    <Source>
      <sourceVersion>...</sourceVersion>
      <sourceVersionID>B61O_a_ext</sourceVersionID>
      <sourceObjectID>1</sourceObjectID>
      <expression>| DAL 2 script content...</expression>
      <expressionLanguageType>Baan4C</expressionLanguageType>
      <sourceType>2</sourceType>
      <sourceDescription>Billing Batch Header</sourceDescription>
      <sourceName>txcmg011</sourceName>
    </Source>
    <documentation/>
    <Attachment><type>techdoc</type><name>txcmg011</name></Attachment>
    <application>EXTce01107</application>
  </DR_Module>
  <application>EXTce01107</application>
</DR_Table>
```

---

## 2. Domain Schema (`.dmn`)

Root element is bare `<DR_Domain>`, with `<documentation/>` immediately after `</Version>`.
Ecore native datatype codes: `1`=Byte, `2`=Double, `3`=Long, `5`=Numeric, `6`=String, `7`=Enum, `9`=Date, `12`=UTC Date/Time, `14`=UTC.

> **Important Invariants:**
> - Enum domains (`nativeDatatype=7`) **MUST** use `<Facet><type>totalDigits</type>` (NOT `maxLength`).
> - Numeric domains (`3`/`5`) emit `totalDigits` (+ `fractionDigits` for `5`); string/other domains emit `maxLength` and `minLength`.
> - Domain and Enum descriptions are backed by server labels (`txcmg.rmkc005.lbl`); push via `put-component` / `--push`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Domain>
  <description>Remark Cheque</description>
  <versionID>B61O_a_ext</versionID>
  <type>domain</type>
  <name>txcmg.rmkc</name>
  <Version>
    <ObjectID/><classID/><checkInLabel/><documentation/>
    <isExpired>no</isExpired><isCheckedOutParallel>no</isCheckedOutParallel><isCheckedOut>no</isCheckedOut>
    <modificationDateTime>1970-01-01T00:00:00Z</modificationDateTime>
    <creationDateTime>1970-01-01T00:00:00Z</creationDateTime>
  </Version>
  <documentation/>
  <Attachment><type>relnotes</type><name>txcmg.rmkc</name></Attachment>
  <Attachment><type>techdoc</type><name>txcmg.rmkc</name></Attachment>
  <Enumeration>
    <descriptionReference>txcmg.rmkc005</descriptionReference>
    <description>Receive Cheque</description>
    <name>rmkc01</name>
    <position>5</position>
  </Enumeration>
  <rangeMessage/><range/><displayFormat/>
  <roundingMethod>4</roundingMethod><divideFactor>0</divideFactor>
  <displayLength>20</displayLength><internalFormat/><conversion>4</conversion><alignment>5</alignment>
  <application>EXTce01107</application>
  <datatype>
    <Facet><value>20</value><type>totalDigits</type></Facet>
    <nativeDatatype>7</nativeDatatype>
  </datatype>
</DR_Domain>
```

---

## 3. Label Schema (`.lbl`) & Package-Prefix Context Matrix

Root element is bare `<DR_Label>` with one or more `<LabelVariant>` elements (`isActive=1`, `height=1`, `language=2` for English):
- **`<context>`**: `1`=table field/general, `2`=session/table/index/menu description, `3`=enum constant, `10`=FormCommand.
- **`<length>`**: character count of `<description>` (`>= description.chars().count()`).
- **`<keyword>`**: uppercase first **10** characters of `<description>`, trimmed.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Label>
  <description>Remark Cheque</description>
  <versionID>B61O_a_ext</versionID>
  <type>label</type>
  <name>txtxcmg011.rmkc</name>
  <Version>...</Version>
  <Attachment><type>techdoc</type><name>txtxcmg011.rmkc</name></Attachment>
  <LabelVariant>
    <keyword>REMARK CHE</keyword>
    <isActive>1</isActive>
    <description>Remark Cheque</description>
    <height>1</height>
    <length>13</length>
    <context>1</context>
    <language>2</language>
  </LabelVariant>
  <application>EXTce01107</application>
</DR_Label>
```

| Context | Stored / Entered Value | Why |
|---|---|---|
| `.lbl` file & `<DR_Label><name>` | Server UI table column: `txtxcmg011.rmkc` <br> `yaml_compiler` table column: `txcmg011.btno` <br> Enum constant: `txcmg.rmkc005` | LN Studio Table Editor prepends active package `tx`; `yaml_compiler` avoids double `txtx` when `table.code` already starts with `package`. |
| `.tbl` `<Column><descriptionReference>` vs. Studio UI | XML matches `.lbl` name (`txtxcmg011.rmkc` or `txcmg011.btno`) <br> **LN Studio UI input: `txcmg011.rmkc`** | Studio Table Editor UI implicitly prepends `tx`. |
| `.ses` `<FormField><fieldLabel>` | `txcmg011.rmkc` | Strips one leading package prefix for package-local/cloned labels (`tc*` inherited labels keep full code). |
| `.dmn` `<Enumeration><descriptionReference>` | `txcmg.rmkc005` | Single `tx` prefix only. |

---

## 4. Session Schema (`.ses` / `<DR_Controller>`)

Root element is bare `<DR_Controller>`. Per `tde_schema_0640.json`, `<subType>` is emitted directly under `<DR_Controller>` and `<FormCommand>` elements live **inside `<Form>`** (before `<PhysicalFormLayout>`). Supports `<ControllerReportRelationship>`, `<ControllerSynchronizedChildRelationship>`, `<StandardCommand>`, custom `<FormGroup>`s, and full `<FormField>` attributes with RFC-4122 UUIDs.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Controller>
  <description>Billing Batch MMT Controller</description>
  <versionID>B61O_a_ext</versionID>
  <type>session</type>
  <name>txcmg0110m100</name>
  <Version>...</Version>
  <descriptionReference>txcmg0110m100</descriptionReference>
  <windowType>3</windowType>
  <subType>1</subType>

  <ControllerTableRelationship>
    <showView>false</showView><dynIndexSwitching>1</dynIndexSwitching>
    <IndexUsage><nrGroupFields>0</nrGroupFields><sequence>0</sequence><active>false</active><position>1</position></IndexUsage>
    <toTable>txcmg011</toTable><position>1</position><descriptionReference>txcmg011</descriptionReference>
    <description>Billing Batch Header</description><name>txcmg011</name>
  </ControllerTableRelationship>

  <ControllerSatelliteRelationship>
    <name>txcmg0510m000</name><description>Billing Batch Lines</description><descriptionReference>txcmg0510m000</descriptionReference>
    <position>1</position><documentation/><versionID>B61O_a_ext</versionID><Version>...</Version><toSession>txcmg0510m000</toSession><initialHidden>false</initialHidden>
  </ControllerSatelliteRelationship>

  <ControllerReportRelationship>
    <name>txcmg04010100</name><description>Summary Report</description><descriptionReference>txcmg04010100</descriptionReference>
    <group>1</group><position>1</position><documentation/><versionID>B61O_a_ext</versionID><Version>...</Version><toReport>txcmg04010100</toReport>
  </ControllerReportRelationship>

  <ControllerSynchronizedChildRelationship>
    <name>txcmg0512m000</name><description>Child Session</description><descriptionReference>txcmg0512m000</descriptionReference>
    <documentation/><versionID>B61O_a_ext</versionID><Version>...</Version><toSession>txcmg0512m000</toSession>
  </ControllerSynchronizedChildRelationship>

  <StandardCommand><active>true</active><defaultcommand>false</defaultcommand><startcommand>false</startcommand><position>14</position><name>add.set</name></StandardCommand>
  <defaultStartCommand>false</defaultStartCommand>

  <Form>
    <FormCommand>
      <name>exec.user.0</name><description>Generate Billing</description><descriptionReference>txcmg0110m100.cmd1</descriptionReference>
      <type>1</type><position>1</position><sequence>10</sequence><defaultcommand>false</defaultcommand>
      <activationType>5</activationType><activationName>generate.billing</activationName><parent>0</parent>
      <separator>false</separator><showAsButton>true</showAsButton><showOnMenu>true</showOnMenu><initialHidden>false</initialHidden>
      <commandAvailability>1</commandAvailability><multipleExecution>false</multipleExecution><saveBeforeExecution>false</saveBeforeExecution><refreshParent>false</refreshParent><category>5</category>
    </FormCommand>
    <PhysicalFormLayout>
      <FormField>
        <uuid>...</uuid>
        <groupID>2</groupID><sequenceMode>10</sequenceMode><nextField>0</nextField>
        <fieldLabel>txcmg011.btno</fieldLabel><fieldName>txcmg011.btno</fieldName>
        <rowScreenPosition>1</rowScreenPosition><columnScreenPosition>44</columnScreenPosition><sequenceNumber>1</sequenceNumber>
      </FormField>
      <FormGroup><groupID>1</groupID><parentGroup>0</parentGroup><firstChildGroup>2</firstChildGroup>...</FormGroup>
    </PhysicalFormLayout>
    <description>Billing Batch MMT Controller</description>
    <name>txcmg0110m100d</name>
    <horizontal>true</horizontal><custProhibited>false</custProhibited><additionalConstraints>1</additionalConstraints><documentation/><application>EXTce01107</application>
  </Form>

  <DR_Module>
    <description>Billing Batch MMT Controller</description><versionID>B61O_a_ext</versionID><type>library</type><name>txcmg0110m100</name>
    <Version>...</Version>
    <Source><sourceVersion>...</sourceVersion><sourceVersionID>B61O_a_ext</sourceVersionID><sourceObjectID>1</sourceObjectID><expression>| UI 4GL script...</expression><expressionLanguageType>Baan4C</expressionLanguageType><sourceType>1</sourceType><sourceDescription>Billing Batch MMT Controller</sourceDescription><sourceName>txcmg0110m100</sourceName></Source>
    <documentation/><application>EXTce01107</application>
  </DR_Module>
</DR_Controller>
```

---

## 5. Library & Extension Schema (`.lib`)

Root element is bare `<DR_Module>`. Source types: General DLL `sourceType=6` (`<pkg>/library/<mod>/`), Session Extension (`ess`) `sourceType=8` (`<pkg>/library/ess/`), Table Extension (`est`) `sourceType=6` (`<pkg>/library/est/`). Supports `<ModuleRelationship>` entries.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Module>
  <description>Item General DLL</description>
  <versionID>B61O_a_ext</versionID>
  <type>library</type>
  <name>txibddllitem01</name>
  <Version>...</Version>
  <ModuleRelationship><moduleName>tcmcsdll0001</moduleName><position>1</position><description>tcmcsdll0001</description><documentation/><versionID>B61O_a_ext</versionID><Version>...</Version></ModuleRelationship>
  <Source>
    <sourceVersion>...</sourceVersion><sourceVersionID>B61O_a_ext</sourceVersionID><sourceObjectID>1</sourceObjectID>
    <expression>| DLL: txibddllitem01</expression>
    <expressionLanguageType>Baan4C</expressionLanguageType><sourceType>6</sourceType><sourceDescription>Item General DLL</sourceDescription><sourceName>txibddllitem01</sourceName>
  </Source>
  <documentation/>
  <Attachment><type>relnotes</type><name>txibddllitem01</name></Attachment>
  <Attachment><type>techdoc</type><name>txibddllitem01</name></Attachment>
  <additionalConstraints>2610</additionalConstraints><additionalInstructions/><keyword>||</keyword>
  <application>EXTce01107</application>
</DR_Module>
```

---

## 6. Menu Schema (`.mnu`)

Root element is bare `<DR_Menu>`. `<MenuChoice>` supports `menuFieldType` (`1`=session, `2`=submenu, `3`=query, `4`=shell, `5`=separator), `<filterFunction>`, `<filterLibrary>`, `<initialHidden>`, `<isActive>`, and `<processInfo>`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Menu>
  <description>Enhancements</description>
  <versionID>B61O_a_ext</versionID>
  <type>menu</type>
  <name>txgld0000m001</name>
  <Version>...</Version>
  <descriptionReference>txgld0000m001</descriptionReference>
  <MenuChoice>
    <descriptionReference/>
    <description>Withholding Tax Parameter</description>
    <initialHidden>false</initialHidden>
    <filterFunction/><filterLibrary/>
    <isActive>true</isActive>
    <processInfo/>
    <menuFieldName>txcmg9000m000</menuFieldName>
    <menuFieldType>1</menuFieldType>
    <descriptionIsLinked>true</descriptionIsLinked>
    <position>10</position>
  </MenuChoice>
  <Attachment><type>relnotes</type><name>txgld0000m001</name></Attachment>
  <Attachment><type>techdoc</type><name>txgld0000m001</name></Attachment>
  <documentation/>
  <application>EXTce01107</application>
</DR_Menu>
```

---

## 7. Report Schema (`.rpt`, `.rptdsrc`)

Root element is bare `<DR_Report>`. Supports `80`- and `132`-column grids, `<inputField>` on group layouts (`before.field` / `after.field`), `<SSRSDesignPresent>false</SSRSDesignPresent>`, and optional `<Source>` (omitted on layout-only reports, which are allowed in `save` and `put`).

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Report>
  <description>Billing Batch Summary Report</description>
  <versionID>B61O_a_ext</versionID>
  <type>report</type>
  <name>txcmg04010100</name>
  <Version>...</Version>
  <descriptionReference>txcmg04010100</descriptionReference>
  <SSRSDesignPresent>false</SSRSDesignPresent>
  <InputField>
    <label/><nativeDatatype>3</nativeDatatype><isTableField>no</isTableField>
    <sortSequence>1</sortSequence><sortMode>1</sortMode>
    <domain>tcmcs.long</domain><depth>0</depth><fieldname>btno</fieldname>
  </InputField>
  <Layout>
    <PhysicalReportLayout>
      <ReportLayoutText><content>/yAg...</content><position>1</position></ReportLayoutText>
      <ReportOutputField>
        <barCode>0</barCode><font>0</font><maximumTextLines>0</maximumTextLines><minimumTextLines>0</minimumTextLines>
        <underlined>false</underlined><reverse>false</reverse><bold>false</bold><color>8</color>
        <aggregateFunction>0</aggregateFunction><aggregateExpression/><printCondition>1</printCondition>
        <suppressIdenticalValues>false</suppressIdenticalValues><alignment>0</alignment>
        <printLength>9</printLength><linkWithDomain>true</linkWithDomain>
        <domain>tcmcs.long</domain><printExpression>btno</printExpression>
        <rowPosition>1</rowPosition><columnPosition>1</columnPosition><position>1</position>
      </ReportOutputField>
    </PhysicalReportLayout>
    <positioningColumns>1</positioningColumns><extraNeed>0</extraNeed><newPage>false</newPage><lineFont>2</lineFont>
    <rows>2</rows><columns>132</columns><outputExpression>1</outputExpression><sequence>1</sequence><inputField/><layoutType>4</layoutType>
  </Layout>
  <PageSetup>
    <repeatExpression>1</repeatExpression><nrColumns>0</nrColumns>
    <Font><fixedFont>false</fixedFont><defaultFont>1</defaultFont></Font>
    <Paper><height>-1</height><width>132</width></Paper>
    <Margins><footMargin>-1</footMargin><leftMargin>5</leftMargin><bottomMargin>2</bottomMargin><topMargin>2</topMargin></Margins>
  </PageSetup>
  <!-- Optional <Source> (omitted for layout-only reports) -->
  <Source>
    <expression><![CDATA[detail.1:
	layout.1()]]></expression>
    <sourceType>6</sourceType>
    <sourceName>txcmg04010100</sourceName>
  </Source>
  <application>EXTce01107</application>
</DR_Report>
```

---

## 8. Message Schema (`.msg`)

Root element is bare `<DR_Message>` with `<Version>`, `<hasHelp>false</hasHelp>`, and `<MessageTranslation><language>...</language><description>...</description></MessageTranslation>` (`severity`: `1`=Info, `2`=Warning, `3`=Error).

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Message>
  <description>Billing Batch Closed</description>
  <versionID>B61O_a_ext</versionID>
  <type>message</type>
  <name>txcmg0001</name>
  <Version>...</Version>
  <severity>3</severity>
  <hasHelp>false</hasHelp>
  <MessageTranslation><language>2</language><description>Billing batch %1$s has already been finalized.</description></MessageTranslation>
  <application>EXTce01107</application>
</DR_Message>
```

---

## 9. Question Schema (`.qst`, `.que`)

Root element is bare `<DR_Question>` with `<Version>`, `<hasHelp>false</hasHelp>`, and `<QuestionTranslation><language>...</language><description>...</description></QuestionTranslation>`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Question>
  <description>Confirm Batch Finalization</description>
  <versionID>B61O_a_ext</versionID>
  <type>question</type>
  <name>txcmg0002</name>
  <Version>...</Version>
  <severity>2</severity>
  <domain>tcyesno</domain>
  <defaultAnswer>yes</defaultAnswer>
  <hasHelp>false</hasHelp>
  <QuestionTranslation><language>2</language><description>Do you want to finalize billing batch %1$s now?</description></QuestionTranslation>
  <application>EXTce01107</application>
</DR_Question>
```

---

## 10. Include Function Schema (`.fnc`, `.fun`)

Root element is bare `<DR_Module>` with `<type>function</type>`, `<Version>`, `<Source>` (`<sourceVersion>`, `<sourceVersionID>`, `<sourceObjectID>1</sourceObjectID>`, `<expression>`, `<expressionLanguageType>Baan4C</expressionLanguageType>`, `<sourceType>6</sourceType>`), `<documentation/>`, and `<Attachment>`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_Module>
  <description>Billing Tax Calculation Function</description>
  <versionID>B61O_a_ext</versionID>
  <type>function</type>
  <name>txcmgf001</name>
  <Version>...</Version>
  <Source>
    <sourceVersion>...</sourceVersion>
    <sourceVersionID>B61O_a_ext</sourceVersionID>
    <sourceObjectID>1</sourceObjectID>
    <expression><![CDATA[function extern double txcmgf001.calculate_tax(double amount, double rate)
{
	return(amount * (rate / 100.0))
}]]></expression>
    <expressionLanguageType>Baan4C</expressionLanguageType>
    <sourceType>6</sourceType>
    <sourceDescription>Billing Tax Calculation Function</sourceDescription>
    <sourceName>txcmgf001</sourceName>
  </Source>
  <documentation/>
  <Attachment><type>techdoc</type><name>txcmgf001</name></Attachment>
  <application>EXTce01107</application>
</DR_Module>
```

---

## 11. Additional File Schema (`.add`)

Root element is bare `<DR_AdditionalFile>` with `<type>additional</type>`, `<Version>`, `<isEditable>true</isEditable>`, `<includeContent>true</includeContent>`, and `<FileContent><FileString><position>1</position><base64EncodedString>...</base64EncodedString></FileString></FileContent>`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_AdditionalFile>
  <description>Billing Configuration JSON</description>
  <versionID>B61O_a_ext</versionID>
  <type>additional</type>
  <name>txcmgcfg</name>
  <Version>...</Version>
  <isEditable>true</isEditable>
  <keyword1>billing</keyword1>
  <keyword2>config</keyword2>
  <keyword3>tax</keyword3>
  <includeContent>true</includeContent>
  <FileContent><FileString><position>1</position><base64EncodedString>eyJ0YXhSYXRlIjogNy4wfQ==</base64EncodedString></FileString></FileContent>
  <application>EXTce01107</application>
</DR_AdditionalFile>
```

---

## 12. Business Object Schema (`.bus`)

Root element is bare `<DR_BusinessObject>` with `<type>businessobject</type>`, `<Version>`, `<businessObject>`, `<maintainedInStudio>`, `<typeOfBusinessObject>`, `<lowerCaseBusinessObjectName>`, and `<schemaVersion>`.

```xml
<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<DR_BusinessObject>
  <description>Billing Document BO</description>
  <versionID>B61O_a_ext</versionID>
  <type>businessobject</type>
  <name>txcmgbo1</name>
  <Version>...</Version>
  <descriptionReference>txcmgbo1</descriptionReference>
  <documentation/>
  <application>EXTce01107</application>
  <businessObject>txcmgbo1</businessObject>
  <maintainedInStudio>true</maintainedInStudio>
  <typeOfBusinessObject>document</typeOfBusinessObject>
  <lowerCaseBusinessObjectName>txcmgbo1</lowerCaseBusinessObjectName>
  <schemaVersion>1.0</schemaVersion>
</DR_BusinessObject>
```
