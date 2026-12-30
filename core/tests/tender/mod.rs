//! Invented tenders, valid against the official schemas. Nothing here comes from a real project.
#![allow(dead_code)]

/// One of nearly everything that a tender can contain, in GAEB DA XML 3.3.
pub const TENDER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.3">
  <GAEBInfo><Version>3.3</Version><VersDate>2021-05</VersDate><Date>2026-12-01</Date></GAEBInfo>
  <PrjInfo>
    <NamePrj>Musterschule</NamePrj><LblPrj>Neubau einer erfundenen Schule</LblPrj>
    <Cur>EUR</Cur><CurLbl>Euro</CurLbl><UPFracDig>2</UPFracDig>
  </PrjInfo>
  <Award>
    <DP>83</DP>
    <AwardInfo>
      <Cur>EUR</Cur>
      <OpenDate>2027-02-15</OpenDate><OpenTime>10:30:00</OpenTime>
      <SubmLoc>Rathaus, Zimmer 7</SubmLoc>
      <CnstStart>2027-05-03</CnstStart><CnstEnd>2027-11-30</CnstEnd>
    </AwardInfo>
    <OWN>
      <Address>
        <Name1>Stadt Musterstadt</Name1><Name2>Hochbauamt</Name2>
        <Street>Beispielweg 1</Street><PCode>00000</PCode><City>Musterstadt</City>
      </Address>
      <AwardNo>M-2027-04</AwardNo>
    </OWN>
    <CnstSite><CnstSiteName>Baufeld am Musterplatz</CnstSiteName></CnstSite>
    <AddText>
      <OutlineAddText><p><span>Vertragsbedingungen</span></p></OutlineAddText>
      <DetailAddText><p><span>Es gilt die VOB.</span></p></DetailAddText>
    </AddText>
    <BoQ ID="BOQ">
      <BoQInfo>
        <Name>Rohbau</Name><LblBoQ>Rohbauarbeiten Schule</LblBoQ><OutlCompl>AllTxt</OutlCompl>
        <BoQBkdn><Type>BoQLevel</Type><Length>2</Length><Num>Yes</Num></BoQBkdn>
        <BoQBkdn><Type>BoQLevel</Type><Length>2</Length><Num>Yes</Num></BoQBkdn>
        <BoQBkdn><Type>Item</Type><Length>4</Length><Num>Yes</Num></BoQBkdn>
        <BoQBkdn><Type>Index</Type><Length>1</Length><Num>No</Num></BoQBkdn>
      </BoQInfo>
      <BoQBody>
        <Remark ID="R1">
          <Description><CompleteText>
            <DetailTxt><Text><p><span>Alle Maße sind am Bau zu prüfen.</span></p></Text></DetailTxt>
            <OutlineText><OutlTxt><TextOutlTxt><span>Vorbemerkungen</span></TextOutlTxt></OutlTxt></OutlineText>
          </CompleteText></Description>
        </Remark>
        <BoQCtgy ID="C1" RNoPart="01">
          <LblTx><p><span>Betonarbeiten</span></p></LblTx>
          <BoQBody>
            <PerfDescr ID="P1">
              <PerfNo>3</PerfNo><PerfLbl>Sichtbeton</PerfLbl>
              <Description><CompleteText>
                <DetailTxt><Text><p><span>Schalung aus glatten Tafeln.</span></p></Text></DetailTxt>
              </CompleteText></Description>
            </PerfDescr>
            <BoQCtgy ID="C11" RNoPart="01">
              <LblTx><p><span>Wände</span></p></LblTx>
              <BoQBody><Itemlist>
                <Item ID="I1" RNoPart="0010">
                  <ALNGroupNo>1</ALNGroupNo><ALNSerNo>0</ALNSerNo>
                  <RefPerfNo IDRef="P1"/>
                  <Qty>125.500</Qty><QU>m²</QU><VAT>19.00</VAT>
                  <Description><CompleteText>
                    <DetailTxt>
                      <Text>
                        <p><span>Wand aus </span><span style="font-weight:bold;">Ortbeton</span><span> C25/30</span></p>
                        <ul><li><span>Dicke 25 cm</span></li><li><span>Höhe bis 3 m</span></li></ul>
                      </Text>
                      <TextComplement MarkLbl="1" Kind="Bidder">
                        <ComplCaption><p><span>Fabrikat der Schalung</span></p></ComplCaption>
                        <ComplBody><p><span>..........</span></p></ComplBody>
                      </TextComplement>
                    </DetailTxt>
                    <OutlineText><OutlTxt><TextOutlTxt><p><span>Wand</span></p><p><span>C25/30, 25 cm</span></p></TextOutlTxt></OutlTxt></OutlineText>
                  </CompleteText></Description>
                </Item>
                <Item ID="I2" RNoPart="0010" RNoIndex="A">
                  <ALNGroupNo>1</ALNGroupNo><ALNSerNo>1</ALNSerNo>
                  <Qty>125.5</Qty><QU>m²</QU><VAT>19.00</VAT>
                  <Description><OutlineText><OutlTxt><TextOutlTxt><span>Wand als Fertigteil</span></TextOutlTxt></OutlTxt></OutlineText></Description>
                </Item>
                <Remark ID="R2">
                  <Description><OutlineText><OutlTxt><TextOutlTxt><span>Die folgenden Positionen nur auf Anordnung</span></TextOutlTxt></OutlTxt></OutlineText></Description>
                </Remark>
                <Item ID="I3" RNoPart="0020">
                  <Provis>WithoutTotal</Provis>
                  <RefDescr>Rep</RefDescr><RefRNo IDRef="I1"/>
                  <Qty>10</Qty><QU>h</QU><VAT>19.00</VAT>
                  <Description><OutlineText><OutlTxt><TextOutlTxt><span>Stundenlohn Facharbeiter</span></TextOutlTxt></OutlTxt></OutlineText></Description>
                </Item>
                <Item ID="I4" RNoPart="0030">
                  <Provis>WithTotal</Provis>
                  <UPBkdn>Yes</UPBkdn>
                  <QtyTBD>Yes</QtyTBD><QU>kg</QU><VAT>7.00</VAT>
                  <Description><OutlineText><OutlTxt><TextOutlTxt><span>Einbauteile</span></TextOutlTxt></OutlTxt></OutlineText></Description>
                </Item>
              </Itemlist></BoQBody>
            </BoQCtgy>
          </BoQBody>
        </BoQCtgy>
        <BoQCtgy ID="C2" RNoPart="02">
          <LblTx><p><span>Baustelleneinrichtung</span></p></LblTx>
          <BoQBody><Itemlist>
            <Item ID="I5" RNoPart="0010">
              <LumpSumItem>Yes</LumpSumItem>
              <QU>psch</QU>
              <Description><CompleteText>
                <DetailTxt><Text><p><span>Baustelle einrichten</span><br/><span>und wieder räumen</span></p></Text></DetailTxt>
              </CompleteText></Description>
              <SumDescr>Yes</SumDescr>
              <SubDescr>
                <SubDNo>1</SubDNo>
                <Description><OutlineText><OutlTxt><TextOutlTxt><span>Kran</span></TextOutlTxt></OutlTxt></OutlineText></Description>
                <Qty>1</Qty><QU>St</QU>
              </SubDescr>
            </Item>
            <MarkupItem ID="M1" RNoPart="0020">
              <MarkupType>AllInCat</MarkupType>
              <Description><OutlineText><OutlTxt><TextOutlTxt><span>Zuschlag für Winterbau</span></TextOutlTxt></OutlTxt></OutlineText></Description>
            </MarkupItem>
            <MarkupItem ID="M2" RNoPart="0030">
              <MarkupType>ListInSubQty</MarkupType>
              <MarkupSubQty><RefItem IDRef="I1"/><SubQty>10.000</SubQty></MarkupSubQty>
              <MarkupSubQty><RefItem IDRef="I5"/></MarkupSubQty>
              <Description><OutlineText><OutlTxt><TextOutlTxt><span>Zuschlag für Nachtarbeit</span></TextOutlTxt></OutlTxt></OutlineText></Description>
            </MarkupItem>
          </Itemlist></BoQBody>
        </BoQCtgy>
        <BoQCtgy ID="C3" RNoPart="03">
          <LblTx><p><span>Abbruch</span></p></LblTx>
          <NotApplBoQ>Yes</NotApplBoQ>
          <BoQBody><Itemlist>
            <Item ID="I6" RNoPart="0010">
              <Qty>1</Qty><QU>St</QU>
              <Description><OutlineText><OutlTxt><TextOutlTxt><span>Wird nicht mehr gebraucht</span></TextOutlTxt></OutlTxt></OutlineText></Description>
            </Item>
          </Itemlist></BoQBody>
        </BoQCtgy>
      </BoQBody>
    </BoQ>
  </Award>
</GAEB>
"#;

/// The smallest tender around the given content of its `BoQBody`, in the older version 3.2.
pub fn around(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<GAEB xmlns="http://www.gaeb.de/GAEB_DA_XML/DA83/3.2">
  <GAEBInfo><Version>3.2</Version><VersDate>2013-10</VersDate><Date>2026-12-01</Date></GAEBInfo>
  <Award><DP>83</DP>
    <BoQ ID="BOQ">
      <BoQInfo><Name>LV 01</Name><LblBoQ>Erfundene Arbeiten</LblBoQ><OutlCompl>AllTxt</OutlCompl>
        <BoQBkdn><Type>Item</Type><Length>4</Length><Num>Yes</Num></BoQBkdn>
      </BoQInfo>
      <BoQBody>{body}</BoQBody>
    </BoQ>
  </Award>
</GAEB>"#
    )
}

/// A Zuschlagsposition of this kind, such as `AllInCat`, for these positions with parts of their quantities.
pub fn surcharge(number: &str, kind: &str, on: &[(&str, Option<&str>)]) -> String {
    let part = |quantity: &str| format!("<SubQty>{quantity}</SubQty>");
    let on = on.iter().map(|(id, quantity)| {
        let quantity = quantity.map(part).unwrap_or_default();
        format!(r#"<MarkupSubQty><RefItem IDRef="I{id}"/>{quantity}</MarkupSubQty>"#)
    });
    format!(
        r#"<MarkupItem ID="M{number}" RNoPart="{number}"><MarkupType>{kind}</MarkupType>{}<Description><OutlineText><OutlTxt>
        <TextOutlTxt><span>Zuschlag</span></TextOutlTxt></OutlTxt></OutlineText></Description></MarkupItem>"#,
        on.collect::<String>()
    )
}

/// A position with this number, quantity and Kurztext.
pub fn item(number: &str, quantity: &str, text: &str) -> String {
    format!(
        r#"<Item ID="I{number}" RNoPart="{number}"><Qty>{quantity}</Qty><QU>m</QU><Description><OutlineText><OutlTxt>
        <TextOutlTxt><span>{text}</span></TextOutlTxt></OutlTxt></OutlineText></Description></Item>"#
    )
}
