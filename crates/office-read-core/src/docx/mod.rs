pub mod document;

pub mod error;

pub mod formatting;

pub mod headers;

pub mod hyperlink;

pub mod image;

pub mod numbering;

pub mod paragraph;

pub mod styles;

pub mod table;

pub mod text;

pub use document::{BlockElement, Body};
pub use error::{DocxError, Result};
pub use headers::{HeaderFooter, SectionProperties};
pub use hyperlink::{Hyperlink, HyperlinkTarget};
pub use image::DrawingInfo;
pub use numbering::NumberingDefinitions;
pub use paragraph::{BreakType, Paragraph, ParagraphContent, Run, RunContent};
pub use styles::StyleSheet;
pub use table::{Table, TableCell, TableRow};

use std::io::{Read, Seek};

use log::debug;
use quick_xml::events::Event;

use crate::core::opc::OpcReader;
use crate::core::relationships::{TargetMode, rel_types};
use crate::core::xml;

use self::formatting::{parse_paragraph_properties_fast, parse_run_properties_fast};
use self::headers::HeaderFooterRef;

type CoreResult<T> = crate::core::Result<T>;

fn make_content_reader(xml_data: &[u8]) -> quick_xml::Reader<&[u8]> {
    let mut reader = quick_xml::Reader::from_reader(xml_data);
    reader.config_mut().check_end_names = false;
    reader.config_mut().check_comments = false;
    reader
}

fn charge_model_item(resource: &'static str) -> CoreResult<()> {
    crate::budget::charge_model_items(resource, 1).map_err(crate::map_office_error_to_core)
}

fn charge_model_text(resource: &'static str, bytes: usize) -> CoreResult<()> {
    crate::budget::charge_model_text(resource, bytes).map_err(crate::map_office_error_to_core)
}

#[derive(Debug, Clone)]
pub struct DocxDocument {
    pub body: Body,

    pub styles: Option<StyleSheet>,

    pub numbering: Option<NumberingDefinitions>,

    pub headers_footers: Vec<HeaderFooter>,
}

impl DocxDocument {
    pub fn from_reader<R: Read + Seek>(reader: R) -> Result<Self> {
        let opc = OpcReader::new(reader)?;
        Self::from_opc(opc)
    }

    fn from_opc<R: Read + Seek>(mut opc: OpcReader<R>) -> Result<Self> {
        debug!("DocxDocument: parsing started");
        let main_part = opc.main_document_part()?;
        let doc_rels = opc.read_rels_for(&main_part)?;

        let styles = if let Some(rel) = doc_rels.first_by_type(rel_types::STYLES) {
            if rel.target_mode != TargetMode::Internal {
                return Err(crate::core::Error::MalformedXml(
                    "styles relationship must be internal".to_owned(),
                )
                .into());
            }
            let part_name = main_part.resolve_relative(&rel.target)?;
            let data = opc.read_part(&part_name)?;
            Some(StyleSheet::parse(&data)?)
        } else {
            None
        };

        let numbering = if let Some(rel) = doc_rels.first_by_type(rel_types::NUMBERING) {
            if rel.target_mode != TargetMode::Internal {
                return Err(crate::core::Error::MalformedXml(
                    "numbering relationship must be internal".to_owned(),
                )
                .into());
            }
            let part_name = main_part.resolve_relative(&rel.target)?;
            let data = opc.read_part(&part_name)?;
            Some(NumberingDefinitions::parse(&data)?)
        } else {
            None
        };

        let doc_data = opc.read_part(&main_part)?;
        let (body, sections) = parse_document(&doc_data, &doc_rels)?;

        let mut headers_footers = Vec::new();
        let mut parse_hf = |hf_ref: &HeaderFooterRef, is_header: bool| -> CoreResult<()> {
            let rel = doc_rels.get_by_id(&hf_ref.relationship_id).ok_or_else(|| {
                crate::core::Error::RelationshipNotFound(hf_ref.relationship_id.clone())
            })?;
            if rel.target_mode != TargetMode::Internal {
                return Err(crate::core::Error::MalformedXml(
                    "header/footer relationship must be internal".to_owned(),
                ));
            }
            let part_name = main_part.resolve_relative(&rel.target)?;
            let data = opc.read_part(&part_name)?;
            let content = parse_body_elements(&data)?;
            headers_footers.push(HeaderFooter { content, is_header });
            Ok(())
        };
        for section in &sections {
            for hf_ref in &section.header_refs {
                parse_hf(hf_ref, true)?;
            }
            for hf_ref in &section.footer_refs {
                parse_hf(hf_ref, false)?;
            }
        }

        debug!(
            "DocxDocument: {} block elements, {} sections",
            body.elements.len(),
            sections.len()
        );
        Ok(DocxDocument {
            body,
            styles,
            numbering,
            headers_footers,
        })
    }
}

fn parse_body_elements(xml_data: &[u8]) -> CoreResult<Vec<BlockElement>> {
    let mut reader = make_content_reader(xml_data);
    let mut elements = Vec::new();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => match e.local_name().as_ref() {
                b"p" => {
                    charge_model_item("office_docx_model_items")?;
                    elements.push(BlockElement::Paragraph(parse_paragraph(&mut reader)?));
                }
                b"tbl" => {
                    charge_model_item("office_docx_model_items")?;
                    elements.push(BlockElement::Table(parse_table(&mut reader)?));
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(elements)
}

fn parse_document(
    xml_data: &[u8],
    rels: &crate::core::relationships::Relationships,
) -> CoreResult<(Body, Vec<SectionProperties>)> {
    let mut reader = make_content_reader(xml_data);
    let mut elements = Vec::new();
    let mut sections = Vec::new();
    let mut in_body = false;

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => match e.local_name().as_ref() {
                b"body" => {
                    in_body = true;
                }
                b"p" if in_body => {
                    charge_model_item("office_docx_model_items")?;
                    elements.push(BlockElement::Paragraph(parse_paragraph(&mut reader)?));
                }
                b"tbl" if in_body => {
                    charge_model_item("office_docx_model_items")?;
                    elements.push(BlockElement::Table(parse_table(&mut reader)?));
                }
                b"sectPr" if in_body => {
                    charge_model_item("office_docx_model_items")?;
                    sections.push(parse_section_properties(&mut reader, e)?);
                }
                _ => {}
            },
            Event::End(ref e) if e.local_name().as_ref() == b"body" => {
                in_body = false;
            }
            Event::Eof => break,
            _ => {}
        }
    }

    resolve_hyperlinks(&mut elements, rels)?;

    let mut break_sections: Vec<SectionProperties> = Vec::new();
    for el in &elements {
        if let BlockElement::Paragraph(p) = el
            && let Some(props) = &p.properties
            && let Some(sp) = &props.section_properties
        {
            break_sections.push(sp.clone());
        }
    }
    let mut all_sections = break_sections;
    all_sections.extend(sections);

    let body = Body { elements };
    Ok((body, all_sections))
}

fn resolve_hyperlinks(
    elements: &mut [BlockElement],
    rels: &crate::core::relationships::Relationships,
) -> CoreResult<()> {
    for elem in elements.iter_mut() {
        match elem {
            BlockElement::Paragraph(p) => {
                for content in &mut p.content {
                    if let ParagraphContent::Hyperlink(hl) = content
                        && let HyperlinkTarget::External(ref r_id) = hl.target
                    {
                        let rel = rels.get_by_id(r_id).ok_or_else(|| {
                            crate::core::Error::RelationshipNotFound(r_id.clone())
                        })?;
                        charge_model_text("office_docx_text_bytes", rel.target.len())?;
                        if rel.target_mode == TargetMode::External {
                            hl.target = HyperlinkTarget::External(rel.target.clone());
                        } else {
                            hl.target = HyperlinkTarget::Internal(rel.target.clone());
                        }
                    }
                }
            }
            BlockElement::Table(t) => {
                for row in &mut t.rows {
                    for cell in &mut row.cells {
                        resolve_hyperlinks(&mut cell.content, rels)?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn parse_paragraph(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<Paragraph> {
    let mut paragraph = Paragraph::default();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => match e.local_name().as_ref() {
                b"pPr" => {
                    paragraph.properties = Some(parse_paragraph_properties_fast(reader)?);
                }
                b"r" => {
                    charge_model_item("office_docx_model_items")?;
                    paragraph
                        .content
                        .push(ParagraphContent::Run(parse_run(reader)?));
                }
                b"hyperlink" => {
                    charge_model_item("office_docx_model_items")?;
                    paragraph
                        .content
                        .push(ParagraphContent::Hyperlink(parse_hyperlink(reader, e)?));
                }
                _ => {
                    xml::skip_element_fast(reader)?;
                }
            },
            Event::End(ref e) if e.local_name().as_ref() == b"p" => {
                break;
            }
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated paragraph".to_owned(),
                ));
            }
            _ => {}
        }
    }
    Ok(paragraph)
}

fn parse_run(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<Run> {
    let mut run = Run::default();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => match e.local_name().as_ref() {
                b"rPr" => {
                    run.properties = Some(parse_run_properties_fast(reader)?);
                }
                b"t" => {
                    let text = xml::read_text_content_fast(reader)?;
                    if !text.is_empty() {
                        charge_model_item("office_docx_model_items")?;
                        charge_model_text("office_docx_text_bytes", text.len())?;
                        run.content.push(RunContent::Text(text));
                    }
                }
                b"br" => {
                    let break_type = match xml::optional_attr_str(e, b"w:type")? {
                        Some(ref t) => match t.as_ref() {
                            "page" => BreakType::Page,
                            "column" => BreakType::Column,
                            _ => BreakType::Line,
                        },
                        None => BreakType::Line,
                    };
                    charge_model_item("office_docx_model_items")?;
                    run.content.push(RunContent::Break(break_type));
                    xml::skip_element_fast(reader)?;
                }
                b"drawing" => {
                    if let Some(drawing) = parse_drawing(reader)? {
                        charge_model_item("office_docx_model_items")?;
                        run.content.push(RunContent::Drawing(drawing));
                    }
                }
                _ => {
                    xml::skip_element_fast(reader)?;
                }
            },
            Event::Empty(ref e) => match e.local_name().as_ref() {
                b"br" => {
                    let break_type = match xml::optional_attr_str(e, b"w:type")? {
                        Some(ref t) => match t.as_ref() {
                            "page" => BreakType::Page,
                            "column" => BreakType::Column,
                            _ => BreakType::Line,
                        },
                        None => BreakType::Line,
                    };
                    charge_model_item("office_docx_model_items")?;
                    run.content.push(RunContent::Break(break_type));
                }
                b"tab" => {
                    charge_model_item("office_docx_model_items")?;
                    run.content.push(RunContent::Tab);
                }
                _ => {}
            },
            Event::End(ref e) if e.local_name().as_ref() == b"r" => {
                break;
            }
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml("truncated run".to_owned()));
            }
            _ => {}
        }
    }
    Ok(run)
}

fn parse_hyperlink(
    reader: &mut quick_xml::Reader<&[u8]>,
    start: &quick_xml::events::BytesStart,
) -> CoreResult<Hyperlink> {
    let r_id = xml::optional_attr_str(start, b"r:id")?.map(|v| v.into_owned());
    let anchor = xml::optional_attr_str(start, b"w:anchor")?.map(|v| v.into_owned());

    let target = if let Some(anchor) = anchor {
        charge_model_text("office_docx_text_bytes", anchor.len())?;
        HyperlinkTarget::Internal(anchor)
    } else if let Some(r_id) = r_id {
        charge_model_text("office_docx_text_bytes", r_id.len())?;
        HyperlinkTarget::External(r_id)
    } else {
        return Err(crate::core::Error::MalformedXml(
            "hyperlink has no target".to_owned(),
        ));
    };

    let mut runs = Vec::new();
    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => {
                if e.local_name().as_ref() == b"r" {
                    charge_model_item("office_docx_model_items")?;
                    runs.push(parse_run(reader)?);
                } else {
                    xml::skip_element_fast(reader)?;
                }
            }
            Event::End(ref e) if e.local_name().as_ref() == b"hyperlink" => {
                break;
            }
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated hyperlink".to_owned(),
                ));
            }
            _ => {}
        }
    }

    Ok(Hyperlink { target, runs })
}

fn parse_drawing(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<Option<DrawingInfo>> {
    let mut info: Option<DrawingInfo> = None;

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) => match e.local_name().as_ref() {
                b"inline" => {
                    info = parse_inline_or_anchor_body(reader, true, b"inline")?;
                }
                b"anchor" => {
                    info = parse_inline_or_anchor_body(reader, false, b"anchor")?;
                }
                _ => {
                    xml::skip_element_fast(reader)?;
                }
            },
            Event::End(ref e) if e.local_name().as_ref() == b"drawing" => break,
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated drawing".to_owned(),
                ));
            }
            _ => {}
        }
    }

    Ok(info)
}

fn parse_inline_or_anchor_body(
    reader: &mut quick_xml::Reader<&[u8]>,
    _inline: bool,
    end_local: &[u8],
) -> CoreResult<Option<DrawingInfo>> {
    let mut description = None;
    let mut relationship_id = None;

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) if e.local_name().as_ref() == b"docPr" => {
                description = xml::optional_attr_str(e, b"descr")?.map(|value| value.into_owned());
                xml::skip_element_fast(reader)?;
            }
            Event::Empty(ref e) if e.local_name().as_ref() == b"docPr" => {
                description = xml::optional_attr_str(e, b"descr")?.map(|value| value.into_owned());
            }
            Event::Start(ref e) if e.local_name().as_ref() == b"blip" => {
                relationship_id =
                    xml::optional_prefixed_attr_str(e, b"embed")?.map(|value| value.into_owned());
                xml::skip_element_fast(reader)?;
            }
            Event::Empty(ref e) if e.local_name().as_ref() == b"blip" => {
                relationship_id =
                    xml::optional_prefixed_attr_str(e, b"embed")?.map(|value| value.into_owned());
            }
            Event::Start(_) => {}
            Event::End(ref e) if e.local_name().as_ref() == end_local => break,
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated drawing".to_string(),
                ));
            }
            _ => {}
        }
    }

    if relationship_id.is_some() || description.is_some() {
        let text_bytes = relationship_id.as_ref().map_or(0, String::len)
            + description.as_ref().map_or(0, String::len);
        charge_model_text("office_docx_text_bytes", text_bytes)?;
        Ok(Some(DrawingInfo {
            relationship_id: relationship_id.unwrap_or_default(),
            description,
        }))
    } else {
        Ok(None)
    }
}

fn parse_table(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<Table> {
    let mut rows = Vec::new();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) if e.local_name().as_ref() == b"tr" => {
                charge_model_item("office_docx_model_items")?;
                rows.push(parse_table_row(reader)?);
            }
            Event::Start(_) => {}
            Event::End(ref e) if e.local_name().as_ref() == b"tbl" => break,
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated table".to_string(),
                ));
            }
            _ => {}
        }
    }

    Ok(Table { rows })
}

fn parse_table_row(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<TableRow> {
    let mut cells = Vec::new();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) if e.local_name().as_ref() == b"tc" => {
                charge_model_item("office_docx_model_items")?;
                cells.push(parse_table_cell(reader)?);
            }
            Event::Start(_) => {}
            Event::End(ref e) if e.local_name().as_ref() == b"tr" => break,
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated table row".to_string(),
                ));
            }
            _ => {}
        }
    }

    Ok(TableRow { cells })
}

fn parse_table_cell(reader: &mut quick_xml::Reader<&[u8]>) -> CoreResult<TableCell> {
    let mut content = Vec::new();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) if e.local_name().as_ref() == b"p" => {
                charge_model_item("office_docx_model_items")?;
                content.push(BlockElement::Paragraph(parse_paragraph(reader)?));
            }
            Event::Start(ref e) if e.local_name().as_ref() == b"tbl" => {
                charge_model_item("office_docx_model_items")?;
                content.push(BlockElement::Table(parse_table(reader)?));
            }
            Event::Start(_) => {}
            Event::End(ref e) if e.local_name().as_ref() == b"tc" => break,
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated table cell".to_string(),
                ));
            }
            _ => {}
        }
    }

    Ok(TableCell { content })
}

pub(crate) fn parse_section_properties(
    reader: &mut quick_xml::Reader<&[u8]>,
    _start: &quick_xml::events::BytesStart,
) -> CoreResult<SectionProperties> {
    let mut props = SectionProperties::default();

    loop {
        crate::budget::check_cancelled().map_err(crate::map_office_error_to_core)?;
        match reader.read_event()? {
            Event::Start(ref e) | Event::Empty(ref e) => match e.local_name().as_ref() {
                b"headerReference" => {
                    let rid = xml::optional_prefixed_attr_str(e, b"id")?.ok_or_else(|| {
                        crate::core::Error::MissingAttribute {
                            element: "headerReference".to_owned(),
                            attr: "r:id".to_owned(),
                        }
                    })?;
                    charge_model_item("office_docx_model_items")?;
                    charge_model_text("office_docx_text_bytes", rid.len())?;
                    props.header_refs.push(HeaderFooterRef {
                        relationship_id: rid.into_owned(),
                    });
                }
                b"footerReference" => {
                    let rid = xml::optional_prefixed_attr_str(e, b"id")?.ok_or_else(|| {
                        crate::core::Error::MissingAttribute {
                            element: "footerReference".to_owned(),
                            attr: "r:id".to_owned(),
                        }
                    })?;
                    charge_model_item("office_docx_model_items")?;
                    charge_model_text("office_docx_text_bytes", rid.len())?;
                    props.footer_refs.push(HeaderFooterRef {
                        relationship_id: rid.into_owned(),
                    });
                }
                _ => {}
            },
            Event::End(ref e) if e.local_name().as_ref() == b"sectPr" => {
                break;
            }
            Event::Eof => {
                return Err(crate::core::Error::MalformedXml(
                    "truncated section properties".to_owned(),
                ));
            }
            _ => {}
        }
    }
    Ok(props)
}
